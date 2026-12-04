//! Where the memory goes when a big session is opened (9.7, over budget): the live heap
//! and its high-water mark at each stage of a first subscription, next to RSS, through a
//! counting allocator. A measurement, not a check: it prints and passes. Opt-in, in
//! --release (a debug build allocates differently):
//!
//! `cargo test --release -p ccboard-core --test memory_owners -- --ignored --nocapture`

mod common;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

use ccboard_core::follow::{Follower, Options, Session, Source};
use ccboard_core::paths::Dirs;
use ccboard_core::protocol::hub::{Hub, HubConfig};
use ccboard_core::shell::NoopShell;
use ccboard_core::state::SLICES;
use common::{TempDir, rss, write_big_log};
use serde_json::json;

/// The system allocator, counting the bytes alive and the most alive at once.
struct Counting;

static LIVE: AtomicUsize = AtomicUsize::new(0);
static PEAK: AtomicUsize = AtomicUsize::new(0);

fn grew(by: usize) {
    let now = LIVE.fetch_add(by, Relaxed) + by;
    PEAK.fetch_max(now, Relaxed);
}

unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let p = unsafe { System.alloc(layout) };
        if !p.is_null() {
            grew(layout.size());
        }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, layout: Layout) {
        unsafe { System.dealloc(p, layout) };
        LIVE.fetch_sub(layout.size(), Relaxed);
    }
    unsafe fn realloc(&self, p: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let q = unsafe { System.realloc(p, layout, new_size) };
        if !q.is_null() {
            if new_size >= layout.size() {
                grew(new_size - layout.size());
            } else {
                LIVE.fetch_sub(layout.size() - new_size, Relaxed);
            }
        }
        q
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

fn mb(bytes: usize) -> f64 {
    bytes as f64 / 1e6
}

/// One row: the stage, the live heap now, the most alive since the last row, RSS.
fn row(stage: &str) {
    let live = LIVE.load(Relaxed);
    let peak = PEAK.swap(live, Relaxed);
    println!(
        "{stage:<58} live {:>7.1} MB   peak since last {:>7.1} MB   rss {:>7.0} MB",
        mb(live),
        mb(peak),
        rss() as f64 / 1e6
    );
}

fn session(path: &std::path::Path) -> Session {
    Session {
        path: path.to_path_buf(),
        session_id: "big".into(),
        source: Source::Explicit,
        started: 0.0,
        active: 0.0,
    }
}

#[test]
#[ignore]
fn where_the_memory_goes_when_a_big_session_is_opened() {
    let tmp = TempDir::new();
    let path = tmp.join("big.jsonl");
    let (bytes, lines) = write_big_log(&path, 10_000, 11_000);
    let dirs = Dirs {
        claude: tmp.join("claude"),
        app: tmp.join("app"),
    };
    println!("the log: {:.0} MB, {lines} lines\n", mb(bytes as usize));
    PEAK.store(LIVE.load(Relaxed), Relaxed);
    row("baseline (the log written)");

    // A. the follower alone, poll by poll: what Build::run does before anyone is greeted
    let mut follower = Follower::new(session(&path), &dirs, Options::default());
    row("Follower::new");
    let mut polls = 0;
    while follower.replaying() {
        let batch = follower.poll();
        polls += 1;
        row(&format!(
            "poll {polls}: read {:.0} MB, {} events, {} deltas",
            mb(batch.read as usize),
            batch.events.len(),
            batch.deltas.len()
        ));
        drop(batch);
        row(&format!("poll {polls}: its batch dropped"));
    }
    println!();
    // what the caught-up follower owns, by part (sizes as JSON: a lower bound of the heap)
    let ring: usize = follower
        .history()
        .map(|e| serde_json::to_string(e).map_or(0, |s| s.len()))
        .sum();
    println!(
        "owned after the catch-up: ring {} events {:.1} MB (kept_bytes {:.1} MB), dropped {}",
        follower.kept(),
        mb(ring),
        mb(follower.kept_bytes()),
        follower.dropped()
    );
    for slice in SLICES {
        let size = follower
            .state()
            .snapshot(slice)
            .map_or(0, |v| v.to_string().len());
        if size > 100_000 {
            println!("  slice {slice:<10} {:>7.1} MB as JSON", mb(size));
        }
    }
    println!(
        "  adapter: {} pending calls, {} answered ids",
        follower.adapter().pending_ids().len(),
        follower.adapter().answered_ids().len()
    );
    drop(follower);
    row("the follower dropped");
    println!();

    // B. the hub's path, as the bench test runs it: subscribe, greet, drain
    let hub = Hub::new(HubConfig {
        dirs: dirs.clone(),
        project: tmp.join("project"),
        record: false,
        forced_off: false,
        shell: Arc::new(NoopShell),
    });
    let (id, rx) = hub.connect();
    let canonical = ccboard_core::paths::canonical(&path).unwrap();
    hub.receive(
        id,
        &json!({"type": "subscribe", "sub": "main", "session": canonical, "history": "all"})
            .to_string(),
    );
    row("hub: subscribed (the catch-up on the worker)");
    hub.tick();
    row("hub: ticked (the greeting's frames queued)");
    let mut sizes = Vec::new();
    while let Ok(text) = rx.try_recv() {
        let kind: serde_json::Value = serde_json::from_str(&text).unwrap();
        let name = format!(
            "{}{}",
            kind["type"].as_str().unwrap_or("?"),
            kind["slice"]
                .as_str()
                .map(|s| format!(" {s}"))
                .unwrap_or_default()
        );
        sizes.push((name, text.len()));
    }
    row("hub: drained");
    sizes.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
    for (name, n) in sizes.iter().take(4) {
        println!("  frame {name:<18} {:>7.1} MB", mb(*n));
    }
    drop(sizes);
    drop(hub);
    row("hub dropped");
}
