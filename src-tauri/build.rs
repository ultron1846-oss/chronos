// Build script for Chronos Tauri app
// Copies the chronos binary as a sidecar

use std::env;
use std::path::{Path, PathBuf};
use std::fs;

fn main() {
    // Tell cargo to re-run if the CLI crate changes
    println!("cargo:rerun-if-changed=../crates/cli/Cargo.toml");
    println!("cargo:rerun-if-changed=../crates/cli/src/main.rs");
    println!("cargo:rerun-if-changed=../crates/cli/src/native_server.rs");

    let target = env::var("TARGET").unwrap_or_default();
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());

    // Determine the source binary path
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let workspace_root = manifest_dir.parent().unwrap().parent().unwrap();

    let binary_name = if target.contains("windows") { "chronos.exe" } else { "chronos" };
    let source_binary = workspace_root.join("target").join(&target).join(&profile).join(binary_name);

    // Determine the destination (sidecar directory in resources)
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());
    let sidecar_dir = out_dir.join("sidecar");
    fs::create_dir_all(&sidecar_dir).expect("Failed to create sidecar directory");

    let dest_binary = sidecar_dir.join(binary_name);

    // Copy the binary if it exists
    if source_binary.exists() {
        fs::copy(&source_binary, &dest_binary)
            .unwrap_or_else(|_| panic!("Failed to copy sidecar from {:?} to {:?}", source_binary, dest_binary));
        println!("cargo:warning=Sidecar copied: {:?} -> {:?}", source_binary, dest_binary);
    } else {
        // Try release if debug doesn't exist
        let alt_profile = if profile == "debug" { "release" } else { "debug" };
        let alt_binary = workspace_root.join("target").join(&target).join(alt_profile).join(binary_name);
        if alt_binary.exists() {
            fs::copy(&alt_binary, &dest_binary)
                .expect("Failed to copy sidecar from alternate profile");
            println!("cargo:warning=Sidecar copied from {}: {:?} -> {:?}", alt_profile, alt_binary, dest_binary);
        } else {
            println!("cargo:warning=Sidecar binary not found at {:?} or {:?}. Run 'cargo build --bin chronos' first.", source_binary, alt_binary);
        }
    }

    // Also copy to a known location for tauri bundler
    let bundle_resources = manifest_dir.join("sidecar");
    fs::create_dir_all(&bundle_resources).ok();
    let bundle_dest = bundle_resources.join(binary_name);
    if dest_binary.exists() {
        fs::copy(&dest_binary, &bundle_dest).ok();
    }
}