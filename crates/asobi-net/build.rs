//! Compiles client.c and door.c. On a PC against the system's curl (libcurl4-openssl-dev), on the Switch against ours (switch/curl.sh).
fn main() {
    println!("cargo:rerun-if-changed=src/client.c");
    println!("cargo:rerun-if-changed=src/door.c");
    println!("cargo:rerun-if-env-changed=CURL_DIR");
    let mut build = cc::Build::new();
    build.file("src/client.c").file("src/door.c").warnings(true);
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("horizon") {
        // app/CMakeLists.txt links the library.
        let dir = std::env::var("CURL_DIR").expect("CURL_DIR: run switch/build.sh");
        build.include(format!("{dir}/include"));
    } else {
        println!("cargo:rustc-link-lib=curl");
    }
    build.compile("asobi_net_client");
}
