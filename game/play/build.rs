//! The city is read on the program's only stack, where the PC has a thread for it.
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("dos") {
        println!("cargo:rustc-link-arg-bins=--defsym=__stack_size=0x400000");
    }
}
