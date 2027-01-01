//! What git knows of a change: the target, the files that differ and their text before.

use std::collections::HashMap;
use std::io::{ErrorKind, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::{Error, Result};

/// A checkout and the commits its change is compared with.
#[derive(Debug)]
pub struct Repo {
    root: PathBuf,
    /// The tip of the branch the change lands on.
    tip: String,
    /// The merge base first, then the tip and what is being merged in now.
    bases: Vec<String>,
}

/// One file that differs from the merge base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The path now, or the old one of a deleted file.
    pub path: String,
    /// The path at the merge base, for a renamed file.
    pub old: Option<String>,
    /// Whether the file is gone.
    pub deleted: bool,
}

impl Repo {
    /// Compare the checkout at `root` with `target`.
    ///
    /// # Errors
    ///
    /// When git fails, or the two share no commit.
    pub fn open(root: &Path, target: &str) -> Result<Self> {
        let top = git(root, &["rev-parse", "--show-toplevel"])?;
        let top = PathBuf::from(top.trim());
        let commit = format!("{target}^{{commit}}");
        let tip = git(
            &top,
            &["rev-parse", "--verify", "--end-of-options", &commit],
        )?
        .trim()
        .to_owned();
        let fork = git(&top, &["merge-base", &tip, "HEAD"])?.trim().to_owned();
        let merging = git(&top, &["rev-parse", "--git-path", "MERGE_HEAD"])?;
        let merging = std::fs::read_to_string(top.join(merging.trim())).unwrap_or_default();
        let mut bases = vec![fork];
        for base in std::iter::once(tip.clone()).chain(merging.lines().map(str::to_owned)) {
            if !bases.contains(&base) {
                bases.push(base);
            }
        }
        Ok(Self {
            root: top,
            tip,
            bases,
        })
    }

    /// The tracked files that differ from the merge base, staged and unstaged edits included.
    ///
    /// # Errors
    ///
    /// When git fails.
    pub fn changes(&self) -> Result<Vec<Change>> {
        // The only call that reads edited files through git, so the only one that would run a clean filter.
        let off = filters_off(&self.root)?;
        let mut args: Vec<&str> = off.iter().flat_map(|setting| ["-c", setting]).collect();
        args.extend([
            "diff",
            "--no-ext-diff",
            "--name-status",
            "-z",
            "-M",
            &self.bases[0],
        ]);
        let out = git(&self.root, &args)?;
        let mut parts = out.split('\0');
        let mut found = Vec::new();
        while let Some(status) = parts.next().filter(|status| !status.is_empty()) {
            let mut path = || {
                parts
                    .next()
                    .map(str::to_owned)
                    .ok_or_else(|| Error::new("git diff was cut off"))
            };
            let first = path()?;
            let renamed = status.starts_with('R');
            found.push(Change {
                path: if renamed { path()? } else { first.clone() },
                old: renamed.then_some(first),
                deleted: status == "D",
            });
        }
        Ok(found)
    }

    /// The tracked files of the checkout.
    ///
    /// # Errors
    ///
    /// When git fails.
    pub fn files(&self) -> Result<Vec<String>> {
        let out = git(&self.root, &["ls-files", "-z"])?;
        Ok(out
            .split('\0')
            .filter(|name| !name.is_empty())
            .map(str::to_owned)
            .collect())
    }

    /// The text of a file in the checkout; none for a link, a folder or a file that is gone.
    ///
    /// # Errors
    ///
    /// When the file cannot be read.
    pub fn now(&self, path: &str) -> Result<Option<String>> {
        let full = self.root.join(path);
        let err = |e| Error::new(format!("cannot read {path}: {e}"));
        let kind = match std::fs::symlink_metadata(&full) {
            Ok(kind) => kind,
            Err(e) => {
                if matches!(e.kind(), ErrorKind::NotFound | ErrorKind::NotADirectory) {
                    return Ok(None);
                }
                return Err(err(e));
            }
        };
        if !kind.is_file() {
            return Ok(None);
        }
        let bytes = std::fs::read(&full).map_err(err)?;
        Ok(Some(String::from_utf8_lossy(&bytes).into_owned()))
    }

    /// The text of a file at the tip of the branch the change lands on.
    ///
    /// # Errors
    ///
    /// When git fails.
    pub fn at_target(&self, path: &str) -> Result<Option<String>> {
        Ok(self
            .read(&[format!("{}:{path}", self.tip)])?
            .pop()
            .flatten())
    }

    /// The texts of each change in every commit it is compared with, the merge base first.
    ///
    /// # Errors
    ///
    /// When git fails.
    pub fn before(&self, changes: &[Change]) -> Result<HashMap<String, Vec<String>>> {
        let mut paths = Vec::new();
        let mut names = Vec::new();
        for change in changes {
            for base in &self.bases {
                for path in change.old.iter().chain([&change.path]) {
                    paths.push(&change.path);
                    names.push(format!("{base}:{path}"));
                }
            }
        }
        let mut found: HashMap<String, Vec<String>> = HashMap::new();
        for (path, text) in paths.into_iter().zip(self.read(&names)?) {
            found.entry(path.clone()).or_default().extend(text);
        }
        Ok(found)
    }

    /// Read many objects with one `git cat-file`.
    fn read(&self, names: &[String]) -> Result<Vec<Option<String>>> {
        let cut = || Error::new("git cat-file was cut off");
        if let Some(name) = names.iter().find(|name| name.contains('\n')) {
            return Err(Error::new(format!(
                "a path with a line break cannot be checked: {name:?}"
            )));
        }
        let mut child = command(&self.root, &["cat-file", "--batch"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|e| Error::new(format!("git did not start: {e}")))?;
        let mut input = child.stdin.take().ok_or_else(cut)?;
        let ask = names
            .iter()
            .fold(String::new(), |all, name| all + name + "\n");
        // From its own thread: git stops reading while its answers wait to be read.
        let writer = std::thread::spawn(move || input.write_all(ask.as_bytes()));
        let done = child
            .wait_with_output()
            .map_err(|e| Error::new(format!("git cat-file: {e}")))?;
        if !matches!(writer.join(), Ok(Ok(()))) || !done.status.success() {
            return Err(cut());
        }
        let mut rest = done.stdout.as_slice();
        let mut found = Vec::new();
        for _ in names {
            let end = rest
                .iter()
                .position(|&byte| byte == b'\n')
                .ok_or_else(cut)?;
            let head = String::from_utf8_lossy(&rest[..end]).into_owned();
            rest = &rest[end + 1..];
            if head.ends_with(" missing") {
                found.push(None);
                continue;
            }
            let size: usize = head
                .rsplit(' ')
                .next()
                .and_then(|n| n.parse().ok())
                .ok_or_else(cut)?;
            let body = rest.get(..size).ok_or_else(cut)?;
            found.push(
                head.contains(" blob ")
                    .then(|| String::from_utf8_lossy(body).into_owned()),
            );
            rest = rest.get(size + 1..).ok_or_else(cut)?;
        }
        Ok(found)
    }
}

/// A git call that runs no command named in the checkout's own configuration.
fn command(root: &Path, args: &[&str]) -> Command {
    let mut git = Command::new("git");
    git.args([
        "-c",
        "core.fsmonitor=false",
        "-c",
        "core.hooksPath=/dev/null",
        "-C",
    ])
    .arg(root)
    .args(args);
    git
}

/// The settings that switch off every filter command of the checkout's configuration.
fn filters_off(root: &Path) -> Result<Vec<String>> {
    let names = git(root, &["config", "--list", "--name-only", "-z"])?;
    let mut off = Vec::new();
    for name in names.split('\0') {
        if !name.starts_with("filter.") {
            continue;
        }
        if name.contains('=') {
            let msg = "a filter name containing '=' cannot be disabled with -c";
            return Err(Error::new(msg));
        }
        let setting = if name.ends_with(".required") {
            format!("{name}=false")
        } else {
            format!("{name}=")
        };
        off.push(setting);
    }
    Ok(off)
}

fn git(root: &Path, args: &[&str]) -> Result<String> {
    let done = command(root, args)
        .output()
        .map_err(|e| Error::new(format!("git did not start: {e}")))?;
    if done.status.success() {
        return Ok(String::from_utf8_lossy(&done.stdout).into_owned());
    }
    let why = String::from_utf8_lossy(&done.stderr);
    Err(Error::new(format!(
        "git {} failed: {}",
        args.first().unwrap_or(&""),
        why.trim()
    )))
}
