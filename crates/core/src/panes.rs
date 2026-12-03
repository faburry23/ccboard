//! User panes (step 8.1): a folder with `manifest.json` and static files, installed as a
//! copy under `<app dir>/panes/<id>/`. The server serves them under `/panes/<id>/` with a
//! strict Content-Security-Policy; the board runs each in a sandboxed iframe. This module
//! only reads and writes files.
//!
//! `manifest.json`: the board's pane manifest (PLAN 9.2) plus `entry`, `version` and
//! `permissions`:
//!
//! ```json
//! {"id": "letter-count", "title": "Letter count", "kind": "passive",
//!  "slices": ["turns"], "version": "1.0.0", "entry": "index.html",
//!  "permissions": {"query": false, "network": []}}
//! ```
//!
//! What the user accepted at install (the network origins, the database) is kept next to
//! the copy in `ccboard-install.json`, which the pane's own files cannot provide.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where installed panes live.
pub fn dir(app: &Path) -> PathBuf {
    app.join("panes")
}

/// The install record's file name.
pub const INSTALL: &str = "ccboard-install.json";

/// The most a pane's folder may hold.
pub const MAX_BYTES: u64 = 20 * 1024 * 1024;

/// What a pane asks for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Permissions {
    /// Read-only SQL on the database (`query`).
    pub query: bool,
    /// Origins it may fetch from (`https://api.example.com`).
    pub network: Vec<String>,
}

/// A pane's `manifest.json` (unknown fields are kept for the board).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Manifest {
    /// Letters, digits and `-`; also its folder's name and its URL.
    pub id: String,
    /// The title row's name.
    pub title: String,
    /// `passive` or `active`.
    #[serde(default = "passive")]
    pub kind: String,
    /// The slices it reads.
    #[serde(default)]
    pub slices: Vec<String>,
    /// Its version.
    #[serde(default)]
    pub version: String,
    /// The page to load, relative to its folder.
    #[serde(default = "index")]
    pub entry: String,
    /// What it asks for.
    #[serde(default)]
    pub permissions: Permissions,
    /// The other fields (`tileThreshold`, `keys`...), passed on to the board.
    #[serde(flatten)]
    pub rest: serde_json::Map<String, Value>,
}

fn passive() -> String {
    "passive".into()
}
fn index() -> String {
    "index.html".into()
}

/// What the user accepted at install.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Accepted {
    /// The database (`query`).
    pub query: bool,
    /// Network origins.
    pub network: Vec<String>,
}

/// An installed pane: its manifest and what was accepted.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Installed {
    /// The manifest.
    pub manifest: Manifest,
    /// What the user accepted.
    pub accepted: Accepted,
}

/// Why a pane cannot be installed or used.
#[derive(Debug)]
pub enum PaneError {
    /// The manifest is missing or wrong.
    Manifest(String),
    /// A file problem.
    Io(std::io::Error),
    /// No such installed pane.
    Missing(String),
}

impl std::fmt::Display for PaneError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            PaneError::Manifest(m) => write!(f, "manifest.json: {m}"),
            PaneError::Io(e) => write!(f, "{e}"),
            PaneError::Missing(id) => write!(f, "no installed pane named {id:?}"),
        }
    }
}

impl std::error::Error for PaneError {}

impl From<std::io::Error> for PaneError {
    fn from(e: std::io::Error) -> Self {
        PaneError::Io(e)
    }
}

/// A pane id: lowercase letters, digits and `-`, 1 to 40 characters. A built-in
/// pane's id is refused by the board, not here.
pub fn good_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 40
        && id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// An origin a pane may name: `https://host` or `http://host:port`, nothing more.
pub fn good_origin(origin: &str) -> bool {
    let Some(rest) = origin
        .strip_prefix("https://")
        .or_else(|| origin.strip_prefix("http://"))
    else {
        return false;
    };
    !rest.is_empty()
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || ".-:".contains(c))
}

/// A path inside a pane's folder: relative, no `..`, no hidden parts.
pub fn good_path(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('/')
        && path
            .split('/')
            .all(|p| !p.is_empty() && !p.starts_with('.') && p != "..")
}

/// Read and check a folder's manifest.
pub fn read_manifest(folder: &Path) -> Result<Manifest, PaneError> {
    let text = std::fs::read_to_string(folder.join("manifest.json"))
        .map_err(|e| PaneError::Manifest(e.to_string()))?;
    let m: Manifest =
        serde_json::from_str(&text).map_err(|e| PaneError::Manifest(e.to_string()))?;
    if !good_id(&m.id) {
        return Err(PaneError::Manifest(format!(
            "id {:?}: use lowercase letters, digits and -",
            m.id
        )));
    }
    if m.title.trim().is_empty() {
        return Err(PaneError::Manifest("title is empty".into()));
    }
    if m.kind != "passive" && m.kind != "active" {
        return Err(PaneError::Manifest(format!(
            "kind {:?} is not passive or active",
            m.kind
        )));
    }
    if !good_path(&m.entry) || !folder.join(&m.entry).is_file() {
        return Err(PaneError::Manifest(format!(
            "entry {:?} is not a file in the folder",
            m.entry
        )));
    }
    if let Some(bad) = m.permissions.network.iter().find(|o| !good_origin(o)) {
        return Err(PaneError::Manifest(format!(
            "network origin {bad:?}: write https://host"
        )));
    }
    Ok(m)
}

fn copy_tree(from: &Path, to: &Path, total: &mut u64) -> Result<(), PaneError> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with('.') || name == "node_modules" || name == INSTALL {
            continue;
        }
        let kind = entry.file_type()?;
        if kind.is_symlink() {
            continue; // never follow a link out of the folder
        }
        if kind.is_dir() {
            copy_tree(&entry.path(), &to.join(&*name), total)?;
        } else if kind.is_file() {
            *total += entry.metadata()?.len();
            if *total > MAX_BYTES {
                return Err(PaneError::Manifest(format!(
                    "the folder holds more than {} MB",
                    MAX_BYTES / 1024 / 1024
                )));
            }
            std::fs::copy(entry.path(), to.join(&*name))?;
        }
    }
    Ok(())
}

/// Copy a pane's folder into the app folder, replacing an earlier install of the same id,
/// and record what was accepted (only what the manifest asked for).
pub fn install(app: &Path, folder: &Path, accepted: &Accepted) -> Result<Installed, PaneError> {
    let manifest = read_manifest(folder)?;
    let accepted = Accepted {
        query: accepted.query && manifest.permissions.query,
        network: accepted
            .network
            .iter()
            .filter(|o| manifest.permissions.network.contains(o))
            .cloned()
            .collect(),
    };
    let target = dir(app).join(&manifest.id);
    let staging = dir(app).join(format!(".{}.new", manifest.id));
    let _ = std::fs::remove_dir_all(&staging);
    let mut total = 0;
    if let Err(e) = copy_tree(folder, &staging, &mut total) {
        let _ = std::fs::remove_dir_all(&staging);
        return Err(e);
    }
    std::fs::write(
        staging.join(INSTALL),
        serde_json::to_string_pretty(&accepted).unwrap_or_default(),
    )?;
    let _ = std::fs::remove_dir_all(&target);
    std::fs::rename(&staging, &target)?;
    Ok(Installed { manifest, accepted })
}

/// One installed pane.
pub fn get(app: &Path, id: &str) -> Option<Installed> {
    if !good_id(id) {
        return None;
    }
    let folder = dir(app).join(id);
    let manifest = read_manifest(&folder).ok()?;
    if manifest.id != id {
        return None;
    }
    let accepted = std::fs::read_to_string(folder.join(INSTALL))
        .ok()
        .and_then(|t| serde_json::from_str(&t).ok())
        .unwrap_or_default();
    Some(Installed { manifest, accepted })
}

/// Every installed pane, by id.
pub fn list(app: &Path) -> Vec<Installed> {
    let mut out: Vec<Installed> = std::fs::read_dir(dir(app))
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| get(app, &e.file_name().to_string_lossy()))
        .collect();
    out.sort_by(|a, b| a.manifest.id.cmp(&b.manifest.id));
    out
}

/// Remove an installed pane.
pub fn remove(app: &Path, id: &str) -> Result<(), PaneError> {
    if get(app, id).is_none() {
        return Err(PaneError::Missing(id.to_string()));
    }
    std::fs::remove_dir_all(dir(app).join(id))?;
    Ok(())
}

/// The file `path` of an installed pane, when it is one of its files (not the install
/// record, nothing hidden, nothing outside its folder).
pub fn file(app: &Path, id: &str, path: &str) -> Option<PathBuf> {
    if !good_id(id) {
        return None;
    }
    file_in(&dir(app).join(id), path)
}

/// The file `path` inside a pane's folder, by the same rules.
pub fn file_in(folder: &Path, path: &str) -> Option<PathBuf> {
    if !good_path(path) || path == INSTALL {
        return None;
    }
    let root = folder.canonicalize().ok()?;
    let full = root.join(path).canonicalize().ok()?;
    (full.starts_with(&root) && full.is_file()).then_some(full)
}

/// A pane served from its own folder while it is being written (`ccboard pane dev`):
/// what it asks for is allowed.
pub fn dev(folder: &Path) -> Result<Installed, PaneError> {
    let manifest = read_manifest(folder)?;
    let accepted = Accepted {
        query: manifest.permissions.query,
        network: manifest.permissions.network.clone(),
    };
    Ok(Installed { manifest, accepted })
}

/// The Content-Security-Policy an installed pane's files are served with: its own files
/// only, and the network origins the user accepted (none by default); it may be framed
/// only by the board (the server's own origin, `'self'`).
pub fn csp(accepted: &Accepted) -> String {
    let connect = if accepted.network.is_empty() {
        "'none'".to_string()
    } else {
        accepted.network.join(" ")
    };
    format!(
        "default-src 'none'; script-src 'self' 'unsafe-inline'; style-src 'self' 'unsafe-inline'; \
         img-src 'self' data:; font-src 'self'; connect-src {connect}; \
         form-action 'none'; base-uri 'none'; frame-ancestors 'self'"
    )
}
