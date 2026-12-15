// Copyright: Anki Software, LLC and contributors
// License: GNU AGPL, version 3 or later; http://www.gnu.org/licenses/agpl.html

//! Each collection keeps its own handle. Only the worker holds the permit,
//! so another collection can start as soon as the worker exits, even if the
//! first result has not been polled. Unloading cannot release it early.

use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::thread::JoinHandle;

pub(super) static BUSY: AtomicBool = AtomicBool::new(false);

pub(super) struct Permit(&'static AtomicBool);

impl Permit {
    pub(super) fn acquire<T>(busy: &'static AtomicBool, pending: &Option<T>) -> Option<Self> {
        if pending.is_some() {
            return None;
        }
        busy.compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| Self(busy))
    }

    pub(super) fn spawn<T: Send + 'static>(
        self,
        run: impl FnOnce() -> T + Send + 'static,
    ) -> JoinHandle<T> {
        std::thread::spawn(move || {
            let _permit = self;
            run()
        })
    }
}

impl Drop for Permit {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use super::*;

    #[test]
    fn alternating_polls_keep_both_results() {
        static TEST_BUSY: AtomicBool = AtomicBool::new(false);
        let mut handles = [None, None];
        let mut starts = [0, 0];
        let releases = [mpsc::channel(), mpsc::channel()];
        let (send, mut receivers): (Vec<_>, Vec<_>) =
            releases.into_iter().map(|(s, r)| (s, Some(r))).unzip();
        let mut poll = |i: usize, slots: &mut [Option<JoinHandle<usize>>; 2]| {
            if let Some(permit) = Permit::acquire(&TEST_BUSY, &slots[i]) {
                let wait = receivers[i].take().unwrap();
                starts[i] += 1;
                slots[i] = Some(permit.spawn(move || {
                    wait.recv().unwrap();
                    i
                }));
            }
        };
        for i in [0, 1, 0, 1] {
            poll(i, &mut handles);
        }
        assert!(handles[1].is_none());
        send[0].send(()).unwrap();
        while !handles[0].as_ref().unwrap().is_finished() {
            std::thread::yield_now();
        }
        for i in [0, 1, 0, 1] {
            poll(i, &mut handles);
        }
        send[1].send(()).unwrap();
        assert_eq!(starts, [1, 1]);
        // Collect out of order.
        for i in [1, 0] {
            assert_eq!(handles[i].take().unwrap().join().unwrap(), i);
        }
    }

    #[test]
    fn detached_worker_keeps_permit_until_exit() {
        static TEST_BUSY: AtomicBool = AtomicBool::new(false);
        let (send, wait) = mpsc::channel();
        let permit = Permit::acquire(&TEST_BUSY, &None::<()>).unwrap();
        drop(permit.spawn(move || wait.recv().unwrap()));
        assert!(Permit::acquire(&TEST_BUSY, &None::<()>).is_none());
        send.send(()).unwrap();
    }
}
