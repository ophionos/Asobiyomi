//! dexvm's own code holds objects while it calls the extension's: the results so far of a `map`, for example. Cleaning up during such
//! a call must leave them. The four extensions of the other tests don't use these parts, so this has a small program of its own.
use dexvm::vm::value::JValue;
use dexvm::vm::HeapGuard;
use dexvm::{Context, SandboxOptions};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

#[test]
fn results_so_far_stay() {
    static ASKED: AtomicUsize = AtomicUsize::new(0);
    for method in ["sequence", "observable", "observables"] {
        let mut context = Context::new_with(include_bytes!("in_hand/in_hand.dex"), SandboxOptions::allow_all()).unwrap();
        // Each time it is asked, there seems to be more memory in use, so it cleans up at every chance.
        context.vm().heap = Some(HeapGuard { used: || ASKED.fetch_add(1, Relaxed), step: 0, most: usize::MAX, next: 0 });
        let before = ASKED.load(Relaxed);
        let wrong = context.call("LInHand;", method, &[JValue::Int(200)]).unwrap();
        println!("{method}: {wrong:?} wrong, asked {} times", ASKED.load(Relaxed) - before);
        assert!(matches!(wrong, JValue::Int(0)), "{method}: {wrong:?} of 200 are wrong");
    }
}
