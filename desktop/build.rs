use std::path::PathBuf;

const BUNDLE_PLIST: &str = "assets/macos/Info.plist";
const MACOS: &str = "macos";

fn main() {
    println!("cargo:rerun-if-changed={BUNDLE_PLIST}");
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != MACOS {
        return;
    }
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap_or_default());
    let plist = manifest_dir.join(BUNDLE_PLIST);
    println!("cargo:rustc-link-arg-bins=-Wl,-sectcreate,__TEXT,__info_plist,{}", plist.display());
}
