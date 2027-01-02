//! An extension that reads protobuf: fields that are raw bytes, and fields that the message doesn't have. Made for a publisher's site
//! whose list of pages holds a key for each page (#163). The program is made by hand, see proto/Proto.java.
use dexvm::vm::value::JValue;
use dexvm::{Context, SandboxOptions};

fn read(message: i32) -> String {
    let mut context = Context::new_with(include_bytes!("proto/proto.dex"), SandboxOptions::allow_all()).unwrap();
    let text = context.call("LProto;", "read", &[JValue::Int(message)]).unwrap_or_else(|e| panic!("message {message}: {e}"));
    context.vm().str_of_jvalue(text).unwrap()
}

#[test]
fn bytes_are_bytes_and_what_is_missing_is_null_or_empty() {
    assert_eq!(read(0), "(2 x0.255.7. null [] null)");
    assert_eq!(read(1), "(0 x null [] null)");
    assert_eq!(read(2), "(0 x1. (9 x2. null [] null) [(0 x3. null [] null)(0 x4. null [] null)] x5.)");
}
