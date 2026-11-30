//! Ships the DirectX 12 Agility SDK core beside the executable and exports the
//! two symbols the D3D12 loader reads to pick it (`D3D12SDKVersion`,
//! `D3D12SDKPath`, see `main.rs`).
//!
//! Windows 10's inbox D3D12 core (10.0.19041) stops at shader model 6.5 and
//! refuses the heap-directly-indexed root-signature flags the translated
//! pipelines ask for; the Agility SDK core (1.620) accepts them. Windows 11's
//! inbox core accepts them too, so a build without an SDK next to it keeps the
//! exports out and runs on the system core as before.
//!
//! The core is looked for, in order, in `VICTORY_D3D12_DIR`, then
//! `%LOCALAPPDATA%\XCL\D3D12-620`, `%LOCALAPPDATA%\XCL\D3D12`, and
//! `%LOCALAPPDATA%\victory\D3D12`.

use std::path::{Path, PathBuf};

fn main() {
    println!("cargo:rerun-if-env-changed=VICTORY_D3D12_DIR");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let Some(dir) = sdk_dir() else {
        println!(
            "cargo:warning=no D3D12Core.dll found: the build uses the system D3D12 core \
             (Windows 11 only; set VICTORY_D3D12_DIR to an Agility SDK 1.620 folder for Windows 10)"
        );
        return;
    };
    let Some(profile) = profile_dir() else {
        println!("cargo:warning=cannot find the build's output folder; copy D3D12Core.dll there yourself");
        return;
    };
    let src = dir.join("D3D12Core.dll");
    let dst = profile.join("D3D12Core.dll");
    if let Err(e) = std::fs::copy(&src, &dst) {
        println!(
            "cargo:warning=copying {} to {} failed ({e}); the build uses the system D3D12 core",
            src.display(),
            dst.display()
        );
        return;
    }
    // The loader reads the exports from the executable and loads `.\D3D12Core.dll`.
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKVersion,DATA");
    println!("cargo:rustc-link-arg=/EXPORT:D3D12SDKPath,DATA");
    // An executable with exports needs no import library.
    println!("cargo:rustc-link-arg=/NOIMPLIB");
}

fn sdk_dir() -> Option<PathBuf> {
    if let Some(dir) = std::env::var_os("VICTORY_D3D12_DIR") {
        let dir = PathBuf::from(dir);
        if dir.join("D3D12Core.dll").is_file() {
            return Some(dir);
        }
        println!("cargo:warning=VICTORY_D3D12_DIR has no D3D12Core.dll: {}", dir.display());
        return None;
    }
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from)?;
    [
        local.join("XCL").join("D3D12-620"),
        local.join("XCL").join("D3D12"),
        local.join("victory").join("D3D12"),
    ]
    .into_iter()
    .find(|dir| dir.join("D3D12Core.dll").is_file())
}

/// `<target>/<profile>` from this build script's output folder.
fn profile_dir() -> Option<PathBuf> {
    let out = PathBuf::from(std::env::var_os("OUT_DIR")?);
    out.ancestors().nth(3).map(Path::to_path_buf)
}
