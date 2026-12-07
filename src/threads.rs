//! Work done on several threads, with what comes of it handed back in the
//! order the work was given in.

use std::collections::VecDeque;
use std::ops::ControlFlow;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::Mutex;
use std::thread;

/// What `in_order` hands over for one item.
pub enum Turn<T, R> {
    /// The item as it came. It was not for a worker.
    Item(T),
    /// What a worker made of the item.
    Done(R),
}

/// How many items go to a worker at a time. Handing over one at a time
/// wakes a thread for each, which costs more than a small item does.
const BATCH: usize = 16;

/// How many batches for each worker can be waiting for their turn at a
/// time, done or not. What the workers have made and not yet handed over is
/// held in memory, so this is what bounds it. It is also how far ahead of
/// the turn the items are taken.
const BATCHES_AHEAD: usize = 2;

/// Calls `each` once for every item of `items`, in their order, on the
/// thread that called. An item that `is_for_worker` says yes to is first
/// worked on by one of `threads` other threads, and `each` gets what came of
/// it. Any other item is handed to `each` as it is, and so is every item if
/// the system lets no thread be started.
///
/// `worker` is called once on each thread and gives the function that works
/// on the items there, so that it can hold what one thread needs for itself.
/// With no threads nothing is for a worker. No thread is started before
/// there is an item for one.
///
/// The items are taken a bounded number ahead of the one whose turn it is.
/// When `each` breaks, no further item is handed over, the workers stop
/// after the item they are on, and what `each` gave is the result.
pub fn in_order<T, R, W, B>(
    items: impl Iterator<Item = T>,
    threads: usize,
    is_for_worker: impl Fn(&T) -> bool,
    worker: impl Fn() -> W + Sync,
    mut each: impl FnMut(Turn<T, R>) -> ControlFlow<B>,
) -> ControlFlow<B>
where
    T: Send,
    R: Send,
    W: FnMut(T) -> R,
{
    if threads == 0 {
        return items.map(Turn::Item).try_for_each(each);
    }
    let (to_workers, batches) = mpsc::channel::<(usize, Vec<T>)>();
    let batches = Mutex::new(batches);
    let (to_caller, from_workers) = mpsc::channel::<Message<R>>();
    let stopped = AtomicBool::new(false);
    thread::scope(|scope| {
        // Owned in here, so that the workers are let go also when `each`
        // panics: the scope waits for them before it passes that on.
        let (to_workers, to_caller) = (to_workers, to_caller);
        // A worker is started with each batch until there are `threads` of
        // them, so that few items do not pay for threads they have no use
        // for.
        let mut workers = 0;
        let start_worker = || {
            let to_caller = to_caller.clone();
            let (batches, stopped, worker) = (&batches, &stopped, &worker);
            let started = thread::Builder::new().spawn_scoped(scope, move || {
                let _alarm = Alarm(&to_caller);
                let mut work = worker();
                loop {
                    // The lock is held while waiting, so one worker waits
                    // for a batch and the others for the lock.
                    let Ok(batch) = batches.lock().map(|batches| batches.recv()) else {
                        return;
                    };
                    let Ok((number, batch)) = batch else {
                        return;
                    };
                    let mut done = Vec::with_capacity(batch.len());
                    for item in batch {
                        if stopped.load(Ordering::Relaxed) {
                            return;
                        }
                        done.push(work(item));
                    }
                    if to_caller.send(Message::Done(number, done)).is_err() {
                        return;
                    }
                }
            });
            started.is_ok()
        };

        // What has been taken from `items` and not handed over, in order,
        // but for the items of the batch that is being put together.
        let mut waiting: VecDeque<Waiting<T, R>> = VecDeque::new();
        let mut batch = Vec::new();
        let mut batches_sent = 0;
        let mut items = items.fuse();
        let mut ended = false;
        let outcome = loop {
            while !ended && waiting.len() < threads * BATCHES_AHEAD {
                let item = items.next();
                ended = item.is_none();
                let for_worker = item.as_ref().is_some_and(&is_for_worker);
                // A batch ends when it is full, and before anything that is
                // not for it, which has its turn after the batch.
                if !batch.is_empty() && (batch.len() == BATCH || !for_worker) {
                    if workers < threads && start_worker() {
                        workers += 1;
                    }
                    if workers == 0 {
                        // The system let no thread be started. The items
                        // are left to the caller.
                        waiting.extend(batch.drain(..).map(Waiting::Item));
                    } else {
                        waiting.push_back(Waiting::Batch(batches_sent, None));
                        // The workers are there as long as this thread is.
                        let _ = to_workers.send((batches_sent, std::mem::take(&mut batch)));
                        batches_sent += 1;
                    }
                }
                match item {
                    Some(item) if for_worker => batch.push(item),
                    Some(item) => waiting.push_back(Waiting::Item(item)),
                    None => {}
                }
            }
            let handed_over = match waiting.pop_front() {
                None if ended => break ControlFlow::Continue(()),
                None => continue,
                Some(Waiting::Item(item)) => each(Turn::Item(item)),
                Some(Waiting::Batch(_, Some(done))) => {
                    done.into_iter().map(Turn::Done).try_for_each(&mut each)
                }
                // The batch whose turn it is is still out. The next one to
                // come back may be another.
                Some(Waiting::Batch(number, None)) => {
                    waiting.push_front(Waiting::Batch(number, None));
                    let Ok(Message::Done(number, done)) = from_workers.recv() else {
                        // A worker panicked. Leaving the scope passes it on.
                        break ControlFlow::Continue(());
                    };
                    for waiting in &mut waiting {
                        if matches!(waiting, Waiting::Batch(sent, _) if *sent == number) {
                            *waiting = Waiting::Batch(number, Some(done));
                            break;
                        }
                    }
                    ControlFlow::Continue(())
                }
            };
            if handed_over.is_break() {
                break handed_over;
            }
        };
        // The workers go on until they are told, or have no more to do.
        stopped.store(true, Ordering::Relaxed);
        drop(to_workers);
        outcome
    })
}

/// Something taken from the items that waits for its turn.
enum Waiting<T, R> {
    /// An item that is not for a worker.
    Item(T),
    /// A batch of items, by the number it was sent with, and what the
    /// workers made of them once it is back.
    Batch(usize, Option<Vec<R>>),
}

/// What a worker sends back.
enum Message<R> {
    /// The batch of this number, and what was made of its items, in order.
    Done(usize, Vec<R>),
    /// The worker panicked, and the batch it had will never come.
    Panicked,
}

/// Tells the caller when the worker that holds it panics. The caller would
/// wait for ever for that worker's batch otherwise.
struct Alarm<'a, R>(&'a Sender<Message<R>>);

impl<R> Drop for Alarm<'_, R> {
    fn drop(&mut self) {
        if thread::panicking() {
            let _ = self.0.send(Message::Panicked);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;
    use std::time::Duration;

    /// Runs the numbers below `count` through `in_order` on `threads`
    /// threads. The even ones go to the workers, which double them, some
    /// slower than others. Gives what was handed over.
    fn doubled_evens(count: u32, threads: usize) -> Vec<String> {
        let mut handed_over = Vec::new();
        let outcome: ControlFlow<()> = in_order(
            0..count,
            threads,
            |number| number % 2 == 0,
            || {
                |number: u32| {
                    // The earlier of two neighbours takes longer.
                    thread::sleep(Duration::from_micros(u64::from(50 * (4 - number % 4))));
                    number * 2
                }
            },
            |turn| {
                handed_over.push(match turn {
                    Turn::Item(number) => format!("item {number}"),
                    Turn::Done(number) => format!("done {number}"),
                });
                ControlFlow::Continue(())
            },
        );
        assert!(outcome.is_continue());
        handed_over
    }

    #[test]
    fn everything_is_handed_over_in_the_order_of_the_items() {
        let expected: Vec<String> = (0..500)
            .map(|number| match number % 2 {
                0 => format!("done {}", number * 2),
                _ => format!("item {number}"),
            })
            .collect();
        for threads in [1, 2, 3, 8] {
            assert_eq!(doubled_evens(500, threads), expected, "{threads} threads");
        }
    }

    #[test]
    fn with_no_threads_every_item_is_handed_over_as_it_came() {
        let expected: Vec<String> = (0..20).map(|number| format!("item {number}")).collect();
        assert_eq!(doubled_evens(20, 0), expected);
    }

    #[test]
    fn nothing_and_a_single_item_are_handed_over_too() {
        assert_eq!(doubled_evens(0, 3), Vec::<String>::new());
        assert_eq!(doubled_evens(1, 3), ["done 0"]);
    }

    /// Runs `count` numbers through `in_order`, all of them for the workers,
    /// which leave them as they are. Gives what was handed over in order.
    fn through_workers(count: usize, threads: usize) -> Vec<usize> {
        let mut handed_over = Vec::new();
        let outcome: ControlFlow<()> = in_order(
            0..count,
            threads,
            |_| true,
            || |number: usize| number,
            |turn| {
                if let Turn::Done(number) = turn {
                    handed_over.push(number);
                }
                ControlFlow::Continue(())
            },
        );
        assert!(outcome.is_continue());
        handed_over
    }

    #[test]
    fn items_come_back_in_order_whatever_their_number_is_to_a_batch() {
        for count in [1, BATCH - 1, BATCH, BATCH + 1, 10 * BATCH + 3, 5000] {
            let expected: Vec<usize> = (0..count).collect();
            assert_eq!(through_workers(count, 4), expected, "{count} items");
        }
    }

    #[test]
    fn worker_function_is_made_once_on_each_thread() {
        let made = AtomicUsize::new(0);
        let mut sum = 0;
        let outcome: ControlFlow<()> = in_order(
            1..=100,
            3,
            |_| true,
            || {
                made.fetch_add(1, Ordering::Relaxed);
                // What the thread holds for itself: how many items it had.
                let mut had = 0;
                move |number: u32| {
                    had += 1;
                    (number, had)
                }
            },
            |turn| {
                if let Turn::Done((number, had)) = turn {
                    assert!(had >= 1);
                    sum += number;
                }
                ControlFlow::Continue(())
            },
        );
        assert!(outcome.is_continue());
        assert_eq!(sum, 5050);
        assert_eq!(made.load(Ordering::Relaxed), 3);
    }

    #[test]
    fn break_ends_the_run_and_is_the_result() {
        for threads in [0, 1, 4] {
            let taken = AtomicUsize::new(0);
            let items = (0..100_000).inspect(|_| {
                taken.fetch_add(1, Ordering::Relaxed);
            });
            let mut handed_over = Vec::new();
            let outcome = in_order(
                items,
                threads,
                |number| number % 3 != 0,
                || |number: u32| number,
                |turn| {
                    let (Turn::Item(number) | Turn::Done(number)) = turn;
                    handed_over.push(number);
                    match number {
                        10 => ControlFlow::Break("ten"),
                        _ => ControlFlow::Continue(()),
                    }
                },
            );
            assert_eq!(outcome, ControlFlow::Break("ten"), "{threads} threads");
            assert_eq!(handed_over, (0..=10).collect::<Vec<u32>>(), "{threads} threads");
            // No more items were taken than can wait for their turn.
            let ahead = threads * BATCHES_AHEAD * BATCH + BATCH;
            assert!(taken.load(Ordering::Relaxed) <= 11 + ahead, "{threads} threads");
        }
    }

    #[test]
    fn items_are_taken_only_a_bounded_number_ahead_of_the_turn() {
        let threads = 2;
        let taken = AtomicUsize::new(0);
        let items = (0..2000).inspect(|_| {
            taken.fetch_add(1, Ordering::Relaxed);
        });
        let mut turn_number = 0;
        let outcome: ControlFlow<()> = in_order(
            items,
            threads,
            |number| number % 5 != 0,
            || |number: u32| number,
            |_| {
                let ahead = taken.load(Ordering::Relaxed) - turn_number;
                assert!(ahead <= threads * BATCHES_AHEAD * BATCH + BATCH, "{ahead} ahead");
                turn_number += 1;
                ControlFlow::Continue(())
            },
        );
        assert!(outcome.is_continue());
        assert_eq!(turn_number, 2000);
    }

    #[test]
    #[should_panic]
    fn panic_of_a_worker_is_passed_on_and_does_not_hang() {
        let _: ControlFlow<()> = in_order(
            0..1000,
            3,
            |_| true,
            || {
                |number: u32| {
                    assert_ne!(number, 100, "this worker gives up");
                    number
                }
            },
            |_| ControlFlow::Continue(()),
        );
    }

    #[test]
    #[should_panic(expected = "the caller gives up")]
    fn panic_of_the_caller_is_passed_on_and_does_not_hang() {
        let _: ControlFlow<()> = in_order(
            0..1000,
            3,
            |_| true,
            || |number: u32| number,
            |turn| {
                if let Turn::Done(100) = turn {
                    panic!("the caller gives up");
                }
                ControlFlow::Continue(())
            },
        );
    }
}
