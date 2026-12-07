// RUSTSEC-2026-0620 affects curve25519-dalek 4.1.3 when compiled
// with nightly and dispatched to AVX-512. RustSec documents stable
// compilation as a workaround. Keep the release toolchain qualified
// and reject attempts to re-enable nightly features via bootstrap.
// This is a mitigation, not an advisory waiver or a dependency fix.
fn main() {
    println!("cargo:rerun-if-env-changed=RUSTC_BOOTSTRAP");
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("PROFILE").as_deref() != Ok("release") {
        return;
    }
    let bootstrap = std::env::var_os("RUSTC_BOOTSTRAP");
    assert!(
        bootstrap.as_ref().is_none_or(|value| value.is_empty() || value == "-1"),
        "DIsRust release qualification forbids enabling nightly features through RUSTC_BOOTSTRAP"
    );
    let rustc = std::env::var_os("RUSTC").expect("Cargo did not specify rustc");
    let output = std::process::Command::new(rustc)
        .arg("--version")
        .arg("--verbose")
        .output()
        .expect("Could not verify Rust toolchain");
    assert!(output.status.success(), "rustc version check failed");
    let version = String::from_utf8(output.stdout).expect("Invalid rustc version output");
    assert!(
        version.lines().any(|line| line.trim() == "release: 1.100.1"),
        "DIsRust release qualification requires pinned stable Rust 1.100.1"
    );
}
