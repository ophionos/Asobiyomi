//! For tools/test-proxy.py: the made-up answer for the address in the first argument. The request's body comes in on stdin; the
//! content type goes out in the first line, then the answer. No output: 404.
use std::io::{Read, Write};

fn main() {
    let url = std::env::args().nth(1).unwrap_or_default();
    let mut body = Vec::new();
    let _ = std::io::stdin().read_to_end(&mut body);
    if let Some((answer, kind)) = asobi_testsites::answer(&url, &body) {
        let mut out = std::io::stdout();
        let _ = writeln!(out, "{kind}").and_then(|()| out.write_all(answer));
    }
}
