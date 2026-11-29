//! User panes (step 8.1): install, list, remove; the manifest's rules; the CSP; the
//! files a pane may serve; only what the manifest asked for can be accepted.

mod common;

use ccboard_core::panes::{self, Accepted};
use common::TempDir;
use serde_json::json;

fn pane_folder(tmp: &TempDir, manifest: serde_json::Value) -> std::path::PathBuf {
    let folder = tmp.join("src-pane");
    std::fs::create_dir_all(folder.join("lib")).unwrap();
    std::fs::write(folder.join("manifest.json"), manifest.to_string()).unwrap();
    std::fs::write(folder.join("index.html"), "<p>hi</p>").unwrap();
    std::fs::write(folder.join("lib/app.js"), "console.log(1)").unwrap();
    std::fs::write(folder.join(".secret"), "no").unwrap();
    folder
}

fn manifest() -> serde_json::Value {
    json!({"id": "letter-count", "title": "Letter count", "kind": "passive",
        "slices": ["turns"], "version": "1.0.0", "tileThreshold": {"w": 200, "h": 100},
        "permissions": {"query": true, "network": ["https://api.example.com"]}})
}

#[test]
fn install_list_remove() {
    let tmp = TempDir::new();
    let app = tmp.join("app");
    let folder = pane_folder(&tmp, manifest());
    // the user accepts the database and an origin the manifest never asked for
    let asked = Accepted {
        query: true,
        network: vec!["https://evil.example".into()],
    };
    let done = panes::install(&app, &folder, &asked).unwrap();
    assert_eq!(
        done.accepted,
        Accepted {
            query: true,
            network: vec![]
        }
    );
    assert_eq!(
        done.manifest.rest["tileThreshold"],
        json!({"w": 200, "h": 100})
    );
    let all = panes::list(&app);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].manifest.entry, "index.html");
    // its files, not hidden ones, not the install record, nothing outside
    assert!(panes::file(&app, "letter-count", "lib/app.js").is_some());
    assert!(panes::file(&app, "letter-count", ".secret").is_none());
    assert!(panes::file(&app, "letter-count", panes::INSTALL).is_none());
    assert!(panes::file(&app, "letter-count", "../letter-count/index.html").is_none());
    assert!(panes::file(&app, "../app", "index.html").is_none());
    // installing again replaces it; remove takes it away
    panes::install(&app, &folder, &Accepted::default()).unwrap();
    assert!(!panes::get(&app, "letter-count").unwrap().accepted.query);
    panes::remove(&app, "letter-count").unwrap();
    assert!(panes::list(&app).is_empty());
    assert!(panes::remove(&app, "letter-count").is_err());
}

#[test]
fn bad_manifests_are_refused_with_the_reason() {
    for (change, says) in [
        (json!({"id": "Bad Id"}), "id"),
        (json!({"title": " "}), "title"),
        (json!({"kind": "loud"}), "kind"),
        (json!({"entry": "missing.html"}), "entry"),
        (json!({"entry": "../index.html"}), "entry"),
        (
            json!({"permissions": {"network": ["ftp://x"]}}),
            "network origin",
        ),
    ] {
        let tmp = TempDir::new();
        let mut m = manifest();
        for (k, v) in change.as_object().unwrap() {
            m[k] = v.clone();
        }
        let folder = pane_folder(&tmp, m);
        let err = panes::install(&tmp.join("app"), &folder, &Accepted::default())
            .unwrap_err()
            .to_string();
        assert!(
            err.starts_with("manifest.json: ") && err.contains(says),
            "{err}"
        );
    }
}

#[test]
fn the_csp_allows_the_accepted_origins_only() {
    let none = panes::csp(&Accepted::default());
    assert!(none.contains("connect-src 'none'"));
    assert!(none.contains("default-src 'none'"));
    assert!(none.contains("frame-ancestors 'self'"));
    let one = panes::csp(&Accepted {
        query: false,
        network: vec!["https://api.example.com".into()],
    });
    assert!(one.contains("connect-src https://api.example.com;"));
}
