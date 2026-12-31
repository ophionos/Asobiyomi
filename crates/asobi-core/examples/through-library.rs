//! Restores a backup into an empty library and makes one from it, for tools/mihon-backup/run.sh: `through-library IN OUT`.

use asobi_core::{Core, Platform};
use serde_json::{json, Value};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [from, to] = args.as_slice() else { panic!("through-library IN OUT") };
    let dir = std::env::temp_dir().join(format!("asobi-through-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("backups")).unwrap();
    std::fs::copy(from, dir.join("backups/in.tachibk")).unwrap();
    let core = Core::start(&dir, Platform::default()).unwrap();
    let ask = |request: Value| {
        let id = core.request(&request.to_string());
        loop {
            let Some(event) = core.next_event() else {
                std::thread::sleep(std::time::Duration::from_millis(1));
                continue;
            };
            let event: Value = serde_json::from_str(&event).unwrap();
            if event["id"] == id && event["event"] != "progress" {
                assert_eq!(event["event"], "done", "{event}");
                return event;
            }
        }
    };
    ask(json!({ "request": "restore", "file": "in.tachibk" }));
    let made = ask(json!({ "request": "make_backup" }));
    std::fs::copy(dir.join("backups").join(made["file"].as_str().unwrap()), to).unwrap();
    drop(core);
    std::fs::remove_dir_all(&dir).unwrap();
}
