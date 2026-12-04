//! The session's project folder, read for the files pane (owner's decision of
//! 2026-11-28): its file list and one file's text for the preview. Read only, inside the
//! project folder only, size-capped. Port of the reference's `files.py`
//! (`project_files`, `read_preview`).

use std::path::{Path, PathBuf};

/// Files listed at most.
pub const MAX_FILES: usize = 20_000;
/// Bytes of a file shown at most.
pub const MAX_PREVIEW: usize = 512 * 1024;
/// Folders a walk skips (the list git would ignore in most projects).
pub const SKIP_DIRS: [&str; 12] = [
    ".git",
    ".venv",
    "venv",
    "node_modules",
    "__pycache__",
    ".mypy_cache",
    ".pytest_cache",
    ".ruff_cache",
    "dist",
    "build",
    ".idea",
    "target",
];

/// Absolute paths of the project's files, with `/` ([`crate::paths::slash`]), and whether the list was cut at
/// [`MAX_FILES`]: git's view (tracked and untracked, not ignored) in a repository,
/// else a walk that skips [`SKIP_DIRS`] and hidden folders.
pub fn files(root: &Path) -> (Vec<String>, bool) {
    if let Some(names) = git_files(root) {
        let cut = names.len() > MAX_FILES;
        let paths = names.into_iter().take(MAX_FILES);
        return (
            paths
                .map(|n| crate::paths::slash(&root.join(n).to_string_lossy()))
                .collect(),
            cut,
        );
    }
    let mut found = Vec::new();
    let cut = walk(root, &mut found);
    (found, cut)
}

fn git_files(root: &Path) -> Option<Vec<String>> {
    let out = crate::state::git::command(root)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .output()
        .ok()?;
    out.status.success().then(|| {
        String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|n| !n.is_empty())
            .map(str::to_string)
            .collect()
    })
}

/// Depth-first, sorted; true when it stopped at [`MAX_FILES`].
fn walk(dir: &Path, found: &mut Vec<String>) -> bool {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return false;
    };
    let mut entries: Vec<_> = entries.flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let name = e.file_name().to_string_lossy().into_owned();
        let Ok(kind) = e.file_type() else { continue };
        if kind.is_dir() {
            if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
                continue;
            }
            if walk(&e.path(), found) {
                return true;
            }
        } else if kind.is_file() {
            if found.len() >= MAX_FILES {
                return true;
            }
            found.push(crate::paths::slash(&e.path().to_string_lossy()));
        }
    }
    false
}

/// A file's text for the preview, or why there is none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Preview {
    /// The text (lossy UTF-8), at most [`MAX_PREVIEW`] bytes; None when not shown.
    pub content: Option<String>,
    /// Why there is no text, or that it was cut ("" when neither).
    pub note: String,
}

/// `path` as a file inside `root`, after following links; None outside it.
fn inside(root: &Path, path: &Path) -> Option<PathBuf> {
    let root = root.canonicalize().ok()?;
    let real = path.canonicalize().ok()?;
    real.starts_with(&root).then_some(real)
}

/// The preview of `path`: only a file inside `root` (links that lead out are refused),
/// never more than [`MAX_PREVIEW`] bytes, nothing for a binary file.
pub fn preview(root: &Path, path: &Path) -> Preview {
    let none = |note: &str| Preview {
        content: None,
        note: note.into(),
    };
    if !path.exists() {
        return none("file no longer exists");
    }
    let Some(real) = inside(root, path) else {
        return none("outside the project folder: not read");
    };
    let Ok(file) = std::fs::File::open(&real) else {
        return none("cannot read it");
    };
    let mut data = Vec::new();
    use std::io::Read;
    if file
        .take(MAX_PREVIEW as u64 + 1)
        .read_to_end(&mut data)
        .is_err()
    {
        return none("cannot read it");
    }
    if data[..data.len().min(8192)].contains(&0) {
        return none("binary file");
    }
    let cut = data.len() > MAX_PREVIEW;
    data.truncate(MAX_PREVIEW);
    Preview {
        content: Some(String::from_utf8_lossy(&data).into_owned()),
        note: if cut {
            "showing the first 512 KB".into()
        } else {
            String::new()
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("ccboard-project-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("src")).unwrap();
        std::fs::create_dir_all(d.join("node_modules/x")).unwrap();
        std::fs::create_dir_all(d.join(".hidden")).unwrap();
        std::fs::write(d.join("src/a.py"), "print(1)\n").unwrap();
        std::fs::write(d.join("README.md"), "# hi\n").unwrap();
        std::fs::write(d.join("node_modules/x/i.js"), "").unwrap();
        std::fs::write(d.join(".hidden/k"), "").unwrap();
        std::fs::write(d.join("img.bin"), [0u8, 1, 2]).unwrap();
        d
    }

    #[cfg(unix)]
    #[test]
    fn listing_the_files_runs_no_program_the_repository_names() {
        // review STA-14: `ls-files --others` runs the repository's `core.fsmonitor` too
        use std::os::unix::fs::PermissionsExt;
        let d = scratch("fsmonitor");
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .arg("-C")
                .arg(&d)
                .args(args)
                .status();
            assert!(ok.unwrap().success(), "git {args:?}");
        };
        let marker = d.with_extension("ran");
        let script = d.with_extension("sh");
        std::fs::write(
            &script,
            format!("#!/bin/sh\ntouch '{}'\n", marker.display()),
        )
        .unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();
        git(&["init", "-q"]);
        git(&["config", "core.fsmonitor", script.to_str().unwrap()]);
        let listed = git_files(&d).unwrap();
        let ran = marker.exists();
        for f in [&marker, &script] {
            let _ = std::fs::remove_file(f);
        }
        let _ = std::fs::remove_dir_all(&d);
        assert!(listed.contains(&"README.md".to_string()));
        assert!(!ran, "git ran the repository's fsmonitor");
    }

    #[test]
    fn a_folder_without_git_is_walked_without_the_noise() {
        let d = scratch("walk");
        let (paths, cut) = files(&d);
        let rel: Vec<String> = paths
            .iter()
            .map(|p| {
                let root = crate::paths::slash(&d.to_string_lossy());
                p.strip_prefix(&*root).unwrap().to_string()
            })
            .collect();
        assert_eq!(rel, ["/README.md", "/img.bin", "/src/a.py"]);
        assert!(!cut);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn previews_stay_inside_the_project_and_skip_binaries() {
        let d = scratch("read");
        assert_eq!(
            preview(&d, &d.join("src/a.py")).content.as_deref(),
            Some("print(1)\n")
        );
        assert_eq!(preview(&d, &d.join("img.bin")).note, "binary file");
        assert_eq!(
            preview(&d, &d.join("gone.txt")).note,
            "file no longer exists"
        );
        let outside = std::env::temp_dir().join(format!("ccboard-outside-{}", std::process::id()));
        std::fs::write(&outside, "secret").unwrap();
        assert_eq!(preview(&d, &outside).content, None);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&outside, d.join("link")).unwrap();
            let p = preview(&d, &d.join("link"));
            assert_eq!(
                (p.content, p.note.as_str()),
                (None, "outside the project folder: not read")
            );
        }
        assert_eq!(
            preview(&d, &d.join("src/../../etc")).content,
            None,
            "no way out with .."
        );
        let _ = std::fs::remove_file(&outside);
        let _ = std::fs::remove_dir_all(&d);
    }
}
