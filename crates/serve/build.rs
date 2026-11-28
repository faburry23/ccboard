//! Choose the board to embed: the built board (`app/dist`, from `pnpm -C app build`)
//! when there is one, else the placeholder page in `board/`.

use std::path::Path;

fn main() {
    let manifest = std::env::var("CARGO_MANIFEST_DIR").expect("cargo sets it");
    let built = Path::new(&manifest).join("../../app/dist");
    let dir = if built.join("index.html").exists() {
        built
    } else {
        Path::new(&manifest).join("board")
    };
    let dir = dir.canonicalize().expect("the board folder exists");
    println!("cargo:rustc-env=CCBOARD_BOARD_DIR={}", dir.display());
    println!("cargo:rerun-if-changed=../../app/dist");
    println!("cargo:rerun-if-changed=board");
}
