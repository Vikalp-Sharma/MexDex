// Copyright (c) 2026 Vikalp Sharma — All Rights Reserved (see LICENSE).

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=mexdex.rc");
    println!("cargo:rerun-if-changed=../../packaging/windows/mexdex.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR"));
        let res_obj = out_dir.join("mexdex_res.o");
        let windres = if Command::new("x86_64-w64-mingw32-windres").arg("--version").output().is_ok() {
            "x86_64-w64-mingw32-windres"
        } else {
            "windres"
        };
        let status = Command::new(windres)
            .args([
                "-i",
                "mexdex.rc",
                "-o",
                &res_obj.display().to_string(),
                "-O",
                "coff",
            ])
            .status()
            .expect("Failed to invoke windres for mexdex.ico resource");
        assert!(status.success(), "windres failed");
        println!("cargo:rustc-link-arg-bin=mexdex={}", res_obj.display());
    }
}
