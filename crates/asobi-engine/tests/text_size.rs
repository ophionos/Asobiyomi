//! An extension asks okio how many bytes a text takes (#32). It stopped with "class not found" before.
use dexvm::vm::value::JValue;
use dexvm::{Context, SandboxOptions};

const TEXT: &str = "(Ljava/lang/String;)J";
const PART: &str = "(Ljava/lang/String;II)J";
const LEFT_OUT: &str = "(Ljava/lang/String;IIILjava/lang/Object;)J";

#[test]
fn a_text_takes_so_many_bytes() {
    let mut context = Context::new_with(include_bytes!("in_hand/in_hand.dex"), SandboxOptions::allow_all()).unwrap();
    let vm = context.vm();
    let mut size = |name: &str, sig: &str, text: &str, numbers: &[i32]| {
        let mut args = vec![vm.alloc_string(text)];
        args.extend(numbers.iter().map(|&n| JValue::Int(n)));
        if sig == LEFT_OUT {
            args.push(JValue::Null);
        }
        match vm.invoke_static("Lokio/Utf8;", name, sig, args) {
            Ok(JValue::Long(bytes)) => Ok(bytes),
            other => Err(format!("{other:?}")),
        }
    };
    // As compiled extensions call it, with everything left out: 0, 0 and 3.
    for (text, bytes) in [("", 0), ("abc", 3), ("é", 2), ("漫画", 6), ("😀", 4), ("a漫😀", 8)] {
        assert_eq!(size("size", TEXT, text, &[]), Ok(bytes), "{text}");
        assert_eq!(size("size$default", LEFT_OUT, text, &[0, 0, 1 | 2]), Ok(bytes), "{text}");
    }
    // Places count as in Java: the face takes two. Half of it is written as "?".
    let text = "a漫😀b";
    for (begin, end, bytes) in [(0, 1, 1), (1, 2, 3), (2, 4, 4), (2, 3, 1), (3, 5, 2), (5, 5, 0)] {
        assert_eq!(size("size", PART, text, &[begin, end]), Ok(bytes), "{begin} to {end}");
    }
    assert_eq!(size("size$default", LEFT_OUT, text, &[1, 0, 2]), Ok(8), "to the end");
    assert_eq!(size("size$default", LEFT_OUT, text, &[9, 2, 1]), Ok(4), "from the start");
    for (begin, end) in [(-1, 1), (2, 1), (0, 6)] {
        assert!(size("size", PART, text, &[begin, end]).is_err(), "{begin} to {end}");
    }
}
