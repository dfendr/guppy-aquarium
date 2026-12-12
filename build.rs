//! Stage runtime assets next to the built binary.
//! Bevy's AssetServer resolves relative paths from the exe directory,
//! so dither.wesl must exist under target/<profile>/assets.

use std::{fs, path::PathBuf};

fn main() {
    let manifest = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let out = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    // OUT_DIR sits under <target>/<profile>/build/...; walk up to the
    // profile dir (where the binary lands), whatever the nesting.
    let profile_dir = out
        .ancestors()
        .find_map(|d| {
            (d.file_name() == Some(std::ffi::OsStr::new("build")))
                .then(|| d.parent().map(|p| p.to_path_buf()))?
        })
        .expect("profile dir");

    let shader_dir = profile_dir.join("assets/shaders");
    fs::create_dir_all(&shader_dir).expect("create asset dir");
    for name in ["dither.wesl", "godray.wesl"] {
        fs::copy(manifest.join("assets/shaders").join(name), shader_dir.join(name))
            .expect("copy shader");
    }

    println!("cargo:rerun-if-changed=assets/shaders/dither.wesl");
    println!("cargo:rerun-if-changed=assets/shaders/godray.wesl");
}