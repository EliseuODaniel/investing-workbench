use std::env;
use std::fs;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let workspace_root = manifest_dir
        .parent()
        .and_then(|p| p.parent())
        .map(PathBuf::from)
        .unwrap_or_else(|| manifest_dir.clone());
    let frontend_dist = workspace_root.join("frontend").join("dist");

    println!("cargo:rerun-if-changed={}", frontend_dist.display());

    let embed_dir = if frontend_dist.is_dir() {
        frontend_dist
    } else {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let fallback = out_dir.join("empty_dist");
        fs::create_dir_all(&fallback).expect("create fallback empty_dist directory");
        fallback
    };

    println!("cargo:rustc-env=IWB_FRONTEND_DIST={}", embed_dir.display());
}
