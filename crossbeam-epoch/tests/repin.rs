use std::{
    sync::atomic::{AtomicUsize, Ordering},
    thread,
};

use crossbeam_epoch::{Atomic, Collector, Shared};

/// Regression test for https://github.com/crossbeam-rs/crossbeam/issues/1392.
///
/// The `Relaxed` flags only make the threads run in this order. Without a `SeqCst` fence in
/// `Local::repin`, Miri reports a use-after-free for some seeds.
#[test]
fn repin_updates_epoch_for_new_loads() {
    static STEP: AtomicUsize = AtomicUsize::new(0);
    fn wait(n: usize) {
        while STEP.load(Ordering::Relaxed) != n {
            thread::yield_now();
        }
    }
    fn done(n: usize) {
        STEP.store(n, Ordering::Relaxed);
    }

    let collector = Collector::new();
    let x = Atomic::new(7u64);
    thread::scope(|s| {
        s.spawn(|| {
            let h = collector.register();
            drop(h.pin());
            wait(0);
            done(1);
            wait(2);
            let mut g = h.pin();
            done(3);
            wait(4);
            g.repin();
            let p = x.load(Ordering::Acquire, &g);
            done(5);
            wait(6);
            if let Some(v) = unsafe { p.as_ref() } {
                assert_eq!(*v, 7);
            }
            drop(g);
        });
        let h = collector.register();
        drop(h.pin());
        wait(1);
        done(2);
        wait(3);
        {
            let g = h.pin();
            let old = x.swap(Shared::null(), Ordering::AcqRel, &g);
            unsafe { g.defer_destroy(old) };
            g.flush();
        }
        done(4);
        wait(5);
        for _ in 0..3 {
            h.pin().flush();
        }
        done(6);
    });
}
