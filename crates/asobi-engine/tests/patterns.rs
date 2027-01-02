//! Java's patterns may name a block of Unicode. Some extensions take the accents off a name that way, already when their settings are
//! shown. The four extensions of the other tests don't, so this has a small program of its own.
use dexvm::{Context, SandboxOptions};

fn text(method: &str) -> String {
    let mut context = Context::new_with(include_bytes!("patterns/patterns.dex"), SandboxOptions::allow_all()).unwrap();
    let answer = context.call("LPatterns;", method, &[]).unwrap_or_else(|e| panic!("{method}: {e:?}"));
    context.vm().str_of_jvalue(answer).unwrap()
}

#[test]
fn accents_come_off() {
    assert_eq!(text("withoutAccents"), "Ete a Noel");
}

#[test]
fn blocks_of_unicode() {
    assert_eq!(text("wrong"), "");
}
