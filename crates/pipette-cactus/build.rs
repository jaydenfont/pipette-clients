//! Links the Cactus static libraries into the Android binary. A build for any
//! other target links nothing.

use std::path::{Path, PathBuf};
use std::process::Command;

/// Overrides which Cactus checkout to link.
const ENGINE_DIR_VAR: &str = "CACTUS_ENGINE_DIR";
/// The pinned submodule, relative to this package.
const VENDOR_DIR: &str = "../../vendor/cactus";

/// Archives under the checkout, in link order.
const ARCHIVES: &[&str] = &[
    "android/libcactus_engine.a",
    "android/mbedtls/arm64-v8a/lib/libmbedtls.a",
    "android/mbedtls/arm64-v8a/lib/libmbedx509.a",
    "android/mbedtls/arm64-v8a/lib/libmbedcrypto.a",
    "cactus-engine/libs/curl/android/arm64-v8a/libcurl.a",
];

/// NDK libraries those archives need. rustc links with the C driver, which adds
/// no C++ runtime of its own.
const SYSTEM_LIBS: &[&str] = &["c++_static", "c++abi", "log", "android", "atomic", "m"];

fn main() -> Result<(), String> {
    println!("cargo:rerun-if-env-changed={ENGINE_DIR_VAR}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android") {
        return Ok(());
    }
    // Absolute, because the linker does not run in this package's directory.
    let engine = match std::env::var_os(ENGINE_DIR_VAR) {
        Some(dir) => PathBuf::from(dir),
        None => {
            let package = std::env::var_os("CARGO_MANIFEST_DIR")
                .ok_or("cargo did not set CARGO_MANIFEST_DIR")?;
            PathBuf::from(package).join(VENDOR_DIR)
        }
    };
    export_commit(&engine);
    // The Cactus archive is LTO bitcode, so the linker generates its code. Without
    // this it emits native thread-locals aligned to 8 bytes, which Android's
    // loader refuses (it wants 64). Cactus's own build gets emulated TLS.
    println!("cargo:rustc-link-arg-bins=-Wl,-plugin-opt=-emulated-tls");
    for relative in ARCHIVES {
        let archive = engine.join(relative);
        if !archive.is_file() {
            return Err(format!(
                "missing Cactus library {}; run `git submodule update --init vendor/cactus` \
                 and then `vendor/cactus/android/build.sh`",
                archive.display()
            ));
        }
        println!("cargo:rerun-if-changed={}", archive.display());
        println!("cargo:rustc-link-arg-bins={}", archive.display());
    }
    for lib in SYSTEM_LIBS {
        println!("cargo:rustc-link-arg-bins=-l{lib}");
    }
    Ok(())
}

/// Tells the tool which Cactus commit it linked, with `-dirty` for local edits.
/// A checkout that git cannot read leaves the commit out of the result.
fn export_commit(engine: &Path) {
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .arg("-C")
            .arg(engine)
            .args(args)
            .output()
            .ok()
            .filter(|output| output.status.success())?;
        let text = String::from_utf8(output.stdout).ok()?;
        Some(text.trim().to_owned())
    };
    // Excluding every tag leaves the bare hash.
    if let Some(commit) = git(&[
        "describe",
        "--always",
        "--dirty",
        "--abbrev=40",
        "--exclude=*",
    ]) {
        println!("cargo:rustc-env=CACTUS_COMMIT={commit}");
    }
    if let Some(head) = git(&["rev-parse", "--absolute-git-dir"]) {
        println!("cargo:rerun-if-changed={head}/HEAD");
    }
}
