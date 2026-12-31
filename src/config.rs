//! `growstop.toml`: the limits, the advice and the list of exceptions.

use globset::{Glob, GlobBuilder, GlobMatcher};
use jiff::civil::Date;
use regex::Regex;
use serde::Deserialize;

use crate::{Error, Result};

/// The name of the configuration file, at the root of the repo.
pub const FILE: &str = "growstop.toml";

/// The configuration of one repo.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Config {
    /// What a refusal tells the author to do.
    pub advice: String,
    /// The rules for scripts.
    pub scripts: Scripts,
    /// Line limits per path; the last match wins.
    pub size: Vec<SizeLimit>,
    /// The files that the rules leave alone, each with its reason.
    pub exception: Vec<Exception>,
    /// Words in the first five lines that mark a generated file; those are not checked.
    pub generated: Vec<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            advice: "split a separate job out of it, or port it to a compiled tool".to_owned(),
            scripts: Scripts::default(),
            size: Vec::new(),
            exception: Vec::new(),
            generated: list(&[
                "@generated",
                "DO NOT EDIT",
                "Code generated",
                "auto-generated",
            ]),
        }
    }
}

/// What counts as a script, as a kept tool and as new logic.
#[derive(Debug, Clone, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Scripts {
    /// File extensions of scripts; a file without one counts when its first line names an interpreter.
    pub extensions: Vec<String>,
    /// A shorter script is glue, unless it keeps state or runs on a timer.
    pub glue_lines: usize,
    /// A longer script gets no new logic.
    pub max_lines: usize,
    /// How many lines of new code in one script still count as a fix or a call.
    pub fix_lines: usize,
    /// How many new lines a split may add beside the code it moves.
    pub split_lines: usize,
    /// A script whose text matches keeps state.
    pub state: String,
    /// Files that run scripts as a gate.
    pub gates: Vec<String>,
    /// Extensions of files that run scripts on a timer or as a service.
    pub units: Vec<String>,
    /// Extensions of files that only mention a script.
    pub not_callers: Vec<String>,
    /// A path that matches is a test.
    pub tests: String,
}

impl Default for Scripts {
    fn default() -> Self {
        Self {
            extensions: list(&["py", "sh"]),
            glue_lines: 50,
            max_lines: 300,
            fix_lines: 10,
            split_lines: 30,
            state: r"\b(sqlite3|fcntl|flock|LOCK_EX)\b|\.(jsonl|db)\b".to_owned(),
            gates: list(&[".pre-commit-config.yaml"]),
            units: list(&["service", "timer"]),
            not_callers: list(&["md", "json", "lock", "svg", "html"]),
            tests:
                r"(^|/)tests?/|(^|/)(test_[^/]*|conftest\.py)$|[._]test\.(py|sh)$|_tests?\.(py|sh)$"
                    .to_owned(),
        }
    }
}

fn list(items: &[&str]) -> Vec<String> {
    items.iter().map(|&item| item.to_owned()).collect()
}

/// One line limit.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SizeLimit {
    /// The files it is for, a glob from the root of the repo.
    pub path: String,
    /// The most lines such a file has.
    pub max_lines: usize,
}

/// One file, or a glob, that the rules leave alone.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exception {
    /// The files it is for, a glob from the root of the repo.
    pub path: String,
    /// Why; it must say something.
    pub reason: String,
    /// The last day it holds, `YYYY-MM-DD`; without it there is no end.
    pub until: Option<String>,
}

/// A configuration whose patterns were checked.
#[derive(Debug)]
pub struct Checked {
    /// The configuration as written.
    pub config: Config,
    /// `scripts.state`.
    pub state: Regex,
    /// `scripts.tests`.
    pub tests: Regex,
    size: Vec<(GlobMatcher, usize)>,
    exceptions: Vec<(GlobMatcher, Option<Date>, String)>,
}

impl Checked {
    /// Read a configuration from its text.
    ///
    /// # Errors
    ///
    /// When it is not valid TOML, has an unknown key, a bad pattern or date, or an exception without a reason.
    pub fn parse(text: &str) -> Result<Self> {
        let config: Config =
            toml::from_str(text).map_err(|e| Error::new(format!("{FILE}: {e}")))?;
        let mut exceptions = Vec::new();
        for item in &config.exception {
            if item.reason.trim().is_empty() {
                return Err(Error::new(format!(
                    "{FILE}: the exception for {} has no reason",
                    item.path
                )));
            }
            let until = item.until.as_deref().map(|day| {
                day.parse::<Date>()
                    .map_err(|e| Error::new(format!("{FILE}: until of {}: {e}", item.path)))
            });
            exceptions.push((glob(&item.path)?, until.transpose()?, item.reason.clone()));
        }
        let size = config
            .size
            .iter()
            .map(|item| Ok((glob(&item.path)?, item.max_lines)))
            .collect::<Result<_>>()?;
        Ok(Self {
            state: pattern("scripts.state", &config.scripts.state)?,
            tests: pattern("scripts.tests", &config.scripts.tests)?,
            size,
            exceptions,
            config,
        })
    }

    /// The line limit of a path, if it has one.
    #[must_use]
    pub fn limit(&self, path: &str) -> Option<usize> {
        self.size
            .iter()
            .rev()
            .find(|(glob, _)| glob.is_match(path))
            .map(|(_, lines)| *lines)
    }

    /// The reason a path is left alone on `today`, if it is.
    #[must_use]
    pub fn excepted(&self, path: &str, today: Date) -> Option<&str> {
        self.exceptions
            .iter()
            .find(|(glob, until, _)| glob.is_match(path) && until.is_none_or(|day| today <= day))
            .map(|(_, _, reason)| reason.as_str())
    }

    /// Whether the head of a file says that a program wrote it.
    #[must_use]
    pub fn is_generated(&self, text: &str) -> bool {
        text.lines().take(5).any(|line| {
            self.config
                .generated
                .iter()
                .any(|mark| line.contains(mark.as_str()))
        })
    }
}

fn glob(path: &str) -> Result<GlobMatcher> {
    GlobBuilder::new(path)
        .literal_separator(true)
        .build()
        .as_ref()
        .map(Glob::compile_matcher)
        .map_err(|e| Error::new(format!("{FILE}: {e}")))
}

fn pattern(key: &str, text: &str) -> Result<Regex> {
    Regex::new(text).map_err(|e| Error::new(format!("{FILE}: {key}: {e}")))
}
