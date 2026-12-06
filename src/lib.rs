// SPDX-License-Identifier: GPL-3.0-or-later
//! SigmaOS-zoxide — frecency-based directory jumper.
//!
//! Tracks visited directories and ranks them by a frecency score so `z`
//! can jump to the most likely match — inspired by zoxide (Arch/
//! SigmaOS staple).
//!
//! The database is a plain text file, one record per line:
//! `count<TAB>last_access_unix<TAB>path`. `count` is the number of
//! recorded visits; `last_access_unix` is the most recent visit.
#![forbid(unsafe_code)]

use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Errors for zoxide operations. Fail-fast: invalid input is rejected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZoxideError {
    /// Path does not exist or is not a directory.
    NotADirectory(String),
    /// Database file could not be read or written.
    Db(String),
    /// Unknown subcommand.
    UnknownCommand(String),
    /// Subcommand requires arguments.
    MissingArgs(String),
}

impl fmt::Display for ZoxideError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotADirectory(p) => write!(f, "not a directory: {p}"),
            Self::Db(e) => write!(f, "database error: {e}"),
            Self::UnknownCommand(c) => write!(f, "unrecognized subcommand: {c}"),
            Self::MissingArgs(c) => write!(f, "subcommand requires arguments: {c}"),
        }
    }
}

impl std::error::Error for ZoxideError {}

/// One tracked directory.
#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub path: String,
    /// Number of recorded visits.
    pub count: u64,
    /// Most recent visit, unix seconds.
    pub last_access: u64,
}

/// Frecency rank: visits weighted by recency.
///
/// `score = count / (hours_since_last + 2)^1.5` — recent, frequently
/// visited directories rank highest. Deterministic given `now`.
pub fn rank(entry: &Entry, now: u64) -> f64 {
    let hours = now.saturating_sub(entry.last_access) as f64 / 3600.0;
    entry.count as f64 / (hours + 2.0).powf(1.5)
}

/// Normalize a user-supplied path: expand `~`, make absolute, resolve
/// `.`/`..` lexically, and canonicalize when the directory exists.
pub fn normalize_path(input: &str) -> Result<PathBuf, ZoxideError> {
    let expanded = if let Some(rest) = input.strip_prefix("~/") {
        let home = std::env::var("HOME").map_err(|_| ZoxideError::NotADirectory(input.into()))?;
        PathBuf::from(home).join(rest)
    } else if input == "~" {
        PathBuf::from(std::env::var("HOME").map_err(|_| ZoxideError::NotADirectory(input.into()))?)
    } else {
        PathBuf::from(input)
    };
    let abs = if expanded.is_absolute() {
        expanded
    } else {
        std::env::current_dir()
            .map_err(|e| ZoxideError::Db(e.to_string()))?
            .join(expanded)
    };
    // Canonicalize resolves symlinks and confirms existence.
    fs::canonicalize(&abs).or_else(|_| {
        // Fall back to lexical normalization for not-yet-existing paths.
        let mut out = PathBuf::new();
        for c in abs.components() {
            match c {
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir => {
                    out.pop();
                }
                other => out.push(other.as_os_str()),
            }
        }
        Ok(out)
    })
}

/// Directory jumper backed by a text-file database.
#[derive(Debug)]
pub struct Zoxide {
    db_path: PathBuf,
}

impl Zoxide {
    /// Create a handle using the default database location:
    /// `$ZOXIDE_DB`, else `$XDG_DATA_HOME/zoxide/db.zo`, else
    /// `~/.local/share/zoxide/db.zo`.
    pub fn new() -> Self {
        Self {
            db_path: Self::default_db_path(),
        }
    }

    /// Create a handle with an explicit database path.
    pub fn with_db(path: impl Into<PathBuf>) -> Self {
        Self {
            db_path: path.into(),
        }
    }

    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    fn default_db_path() -> PathBuf {
        if let Ok(p) = std::env::var("ZOXIDE_DB") {
            return PathBuf::from(p);
        }
        if let Ok(xdg) = std::env::var("XDG_DATA_HOME") {
            if !xdg.is_empty() {
                return PathBuf::from(xdg).join("zoxide/db.zo");
            }
        }
        let home = std::env::var("HOME").unwrap_or_else(|_| "/tmp".into());
        PathBuf::from(home).join(".local/share/zoxide/db.zo")
    }

    fn now() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0)
    }

    /// Load all entries from the database.
    pub fn load(&self) -> Result<Vec<Entry>, ZoxideError> {
        let text = match fs::read_to_string(&self.db_path) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(ZoxideError::Db(e.to_string())),
        };
        let mut out = Vec::new();
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (Some(count), Some(last), Some(path)) = (parts.next(), parts.next(), parts.next())
            else {
                continue; // tolerate corrupt lines
            };
            let (Ok(count), Ok(last)) = (count.parse::<u64>(), last.parse::<u64>()) else {
                continue;
            };
            out.push(Entry {
                path: path.to_string(),
                count,
                last_access: last,
            });
        }
        Ok(out)
    }

    fn save(&self, entries: &[Entry]) -> Result<(), ZoxideError> {
        if let Some(dir) = self.db_path.parent() {
            fs::create_dir_all(dir).map_err(|e| ZoxideError::Db(e.to_string()))?;
        }
        let mut text = String::new();
        for e in entries {
            text.push_str(&format!("{}\t{}\t{}\n", e.count, e.last_access, e.path));
        }
        fs::write(&self.db_path, text).map_err(|e| ZoxideError::Db(e.to_string()))
    }

    /// Record a visit to `path` (must be an existing directory).
    /// Increments the visit count and stamps the current time.
    pub fn add(&self, path: &str) -> Result<String, ZoxideError> {
        let norm = normalize_path(path)?;
        if !norm.is_dir() {
            return Err(ZoxideError::NotADirectory(path.to_string()));
        }
        let key = norm.to_string_lossy().to_string();
        let mut entries = self.load()?;
        let now = Self::now();
        match entries.iter_mut().find(|e| e.path == key) {
            Some(e) => {
                e.count += 1;
                e.last_access = now;
            }
            None => entries.push(Entry {
                path: key.clone(),
                count: 1,
                last_access: now,
            }),
        }
        self.save(&entries)?;
        Ok(key)
    }

    /// Query directories whose path contains every term (case-insensitive),
    /// ranked by frecency. Returns best match first.
    pub fn query(&self, terms: &[&str]) -> Result<Vec<Entry>, ZoxideError> {
        let mut entries = self.load()?;
        let lower: Vec<String> = terms.iter().map(|t| t.to_lowercase()).collect();
        entries.retain(|e| {
            let p = e.path.to_lowercase();
            lower.iter().all(|t| p.contains(t.as_str()))
        });
        let now = Self::now();
        entries.sort_by(|a, b| {
            rank(b, now)
                .partial_cmp(&rank(a, now))
                .unwrap_or(std::cmp::Ordering::Equal)
                .then_with(|| b.last_access.cmp(&a.last_access))
                .then_with(|| a.path.cmp(&b.path))
        });
        Ok(entries)
    }

    /// Remove a tracked directory.
    pub fn remove(&self, path: &str) -> Result<bool, ZoxideError> {
        let norm = normalize_path(path)?;
        let key = norm.to_string_lossy().to_string();
        let mut entries = self.load()?;
        let before = entries.len();
        entries.retain(|e| e.path != key);
        if entries.len() != before {
            self.save(&entries)?;
            return Ok(true);
        }
        Ok(false)
    }

    /// List all tracked directories by rank.
    pub fn list(&self) -> Result<Vec<Entry>, ZoxideError> {
        self.query(&[])
    }

    /// Shell hook snippet for the given shell (`bash`, `zsh`, `fish`).
    pub fn init_snippet(shell: &str) -> Result<&'static str, ZoxideError> {
        match shell {
            "bash" => Ok(
                "_zoxide_hook() { sigmaos-zoxide add \"$PWD\" >/dev/null 2>&1; }\n\
                 precmd_functions+=(_zoxide_hook 2>/dev/null) || true\n\
                 z() { local d; d=\"$(sigmaos-zoxide query --jump \"$@\")\" && cd \"$d\"; }\n",
            ),
            "zsh" => Ok(
                "precmd() { sigmaos-zoxide add \"$PWD\" >/dev/null 2>&1; }\n\
                 z() { local d; d=\"$(sigmaos-zoxide query --jump \"$@\")\" && cd \"$d\"; }\n",
            ),
            "fish" => Ok("function _zoxide_hook --on-event fish_prompt\n\
                 \x20   sigmaos-zoxide add \"$PWD\" >/dev/null 2>&1\n\
                 end\n\
                 function z\n\
                 \x20   set d (sigmaos-zoxide query --jump $argv)\n\
                 \x20   and cd $d\n\
                 end\n"),
            other => Err(ZoxideError::UnknownCommand(format!("init:{other}"))),
        }
    }
}

impl Default for Zoxide {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    static COUNTER: AtomicUsize = AtomicUsize::new(0);

    fn tmp_db() -> PathBuf {
        let n = COUNTER.fetch_add(1, Ordering::SeqCst);
        std::env::temp_dir().join(format!("zoxide-test-{}-{}", std::process::id(), n))
    }

    fn entry(path: &str, count: u64, last: u64) -> Entry {
        Entry {
            path: path.into(),
            count,
            last_access: last,
        }
    }

    #[test]
    fn rank_prefers_recent_and_frequent() {
        let now = 4_000_000u64;
        let old = entry("/a", 10, now - 30 * 86400); // 10 visits, month ago
        let recent = entry("/b", 2, now - 3600); // 2 visits, 1h ago
        assert!(rank(&recent, now) > rank(&old, now));
        // Same recency: more visits wins.
        let more = entry("/c", 5, now - 3600);
        assert!(rank(&more, now) > rank(&recent, now));
    }

    #[test]
    fn add_and_query_roundtrip() {
        let dir = std::env::temp_dir().join(format!("zoxide-dir-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let db = tmp_db();
        let z = Zoxide::with_db(&db);
        let added = z.add(dir.to_str().unwrap()).unwrap();
        assert!(Path::new(&added).is_dir());

        let hits = z.query(&[]).unwrap();
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].count, 1);

        // Second add increments count.
        z.add(dir.to_str().unwrap()).unwrap();
        let hits = z.query(&[]).unwrap();
        assert_eq!(hits[0].count, 2);

        // Term filtering: a non-matching term yields nothing.
        assert!(z.query(&["zzz-no-such-dir-qqq"]).unwrap().is_empty());
        // Matching term finds it.
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        assert_eq!(z.query(&[&name]).unwrap().len(), 1);

        let _ = fs::remove_dir_all(&dir);
        let _ = fs::remove_file(&db);
    }

    #[test]
    fn add_rejects_nonexistent() {
        let z = Zoxide::with_db(tmp_db());
        assert!(matches!(
            z.add("/definitely/not/a/real/dir-xyz"),
            Err(ZoxideError::NotADirectory(_))
        ));
    }

    #[test]
    fn remove_forgets_entry() {
        let dir = std::env::temp_dir().join(format!("zoxide-rm-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let z = Zoxide::with_db(tmp_db());
        z.add(dir.to_str().unwrap()).unwrap();
        assert!(z.remove(dir.to_str().unwrap()).unwrap());
        assert!(z.query(&[]).unwrap().is_empty());
        assert!(!z.remove(dir.to_str().unwrap()).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn tolerates_corrupt_db_lines() {
        let db = tmp_db();
        if let Some(p) = db.parent() {
            fs::create_dir_all(p).unwrap();
        }
        fs::write(&db, "garbage\n1\t2\n3\t4\t/valid/path\n").unwrap();
        let z = Zoxide::with_db(&db);
        let entries = z.load().unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].path, "/valid/path");
        let _ = fs::remove_file(&db);
    }

    #[test]
    fn init_snippets_for_shells() {
        for sh in ["bash", "zsh", "fish"] {
            assert!(Zoxide::init_snippet(sh).unwrap().contains("zoxide"));
        }
        assert!(Zoxide::init_snippet("powershell").is_err());
    }

    #[test]
    fn normalize_expands_and_absolutizes() {
        let cwd = std::env::current_dir().unwrap();
        let p = normalize_path(".").unwrap();
        assert!(p.is_absolute());
        assert_eq!(p, fs::canonicalize(&cwd).unwrap_or(cwd));
    }
}
