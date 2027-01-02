fn main() {
    // Cargo does not read the vendored engine's .cargo/config.toml.
    // Mirror Phase's shadow stack for the browser adapter only.
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("TARGET").as_deref() == Ok("wasm32-unknown-unknown") {
        println!("cargo:rustc-link-arg-cdylib=-z");
        println!("cargo:rustc-link-arg-cdylib=stack-size=16777216");
    }
}
