// Prevents additional console window on Windows in release, DO NOT REMOVE!!
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

/// The program chooses the allocator; the core, a library, takes no side. mimalloc gives
/// freed memory back and fragments less than macOS's malloc: opening a 228 MB session
/// leaves 150 MB less RSS behind (docs/MEASURE.md 9.7, Decisions log 2026-12-03).
#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() {
    ccboard_app_lib::run()
}
