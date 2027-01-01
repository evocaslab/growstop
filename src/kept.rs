//! Which files are scripts, and which scripts are kept tools.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::Path;
use std::sync::LazyLock;

use regex::Regex;

use crate::config::{Checked, FILE};

static SHEBANG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^#!.*\b(uv|python3?|bash|sh)\b").expect("a constant pattern"));
static NAMED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"[\w.-]+").expect("a constant pattern"));
static IMPORTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?m)^\s*(?:from|import)\s+(\w+)").expect("a constant pattern"));

fn name_of(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

pub(crate) fn has_extension(path: &str, list: &[String]) -> bool {
    Path::new(path)
        .extension()
        .is_some_and(|ext| list.iter().any(|known| ext == known.as_str()))
}

/// Whether a file is a script that people wrote and that is not a test.
#[must_use]
pub fn is_script(config: &Checked, path: &str, text: &str) -> bool {
    let known = if Path::new(path).extension().is_some() {
        has_extension(path, &config.config.scripts.extensions)
    } else {
        SHEBANG.is_match(text.lines().next().unwrap_or_default())
    };
    known && !config.tests.is_match(path) && !config.is_generated(text)
}

/// Who calls each of some scripts, and which test files there are.
#[derive(Debug, Default)]
pub struct Uses {
    callers: HashMap<String, BTreeSet<String>>,
    tests: HashSet<String>,
}

impl Uses {
    /// Look for the names of `scripts` in every file of the repo.
    #[must_use]
    pub fn find<'a>(
        config: &Checked,
        scripts: &[&str],
        files: impl Iterator<Item = (&'a str, String)>,
    ) -> Self {
        let wanted: HashSet<&str> = scripts.iter().map(|path| name_of(path)).collect();
        let mut found = Self::default();
        for (path, text) in files {
            if config.tests.is_match(path) {
                found.tests.insert(name_of(path).to_owned());
                continue;
            }
            if has_extension(path, &config.config.scripts.not_callers) || path == FILE {
                continue;
            }
            let mut call = |name: &str| {
                if wanted.contains(name) {
                    found
                        .callers
                        .entry(name.to_owned())
                        .or_default()
                        .insert(path.to_owned());
                }
            };
            for word in NAMED.find_iter(&text) {
                call(word.as_str().trim_end_matches('.'));
            }
            if name_of(path).contains(".py") {
                for module in IMPORTED.captures_iter(&text) {
                    call(&format!("{}.py", &module[1]));
                }
            }
        }
        found
    }

    /// Whether a test file is named after the script: `test_a.py`, `a_test.py`, `a_tests.py` or `a.test.py`.
    fn tested(&self, name: &str) -> bool {
        let (stem, ext) = name.rsplit_once('.').unwrap_or((name, ""));
        self.tests.contains(&format!("test_{name}"))
            || (!ext.is_empty()
                && ["_test", "_tests", ".test"]
                    .iter()
                    .any(|mark| self.tests.contains(&format!("{stem}{mark}.{ext}"))))
    }

    /// Why a script is a kept tool; empty for glue, and for a lone one that nothing uses.
    #[must_use]
    pub fn reasons(&self, config: &Checked, path: &str, text: &str) -> Vec<String> {
        let rules = &config.config.scripts;
        let empty = BTreeSet::new();
        let callers = self.callers.get(name_of(path)).unwrap_or(&empty);
        let long = text.lines().count() >= rules.glue_lines;
        let state = config.state.is_match(text);
        let timer = callers
            .iter()
            .any(|caller| has_extension(caller, &rules.units));
        let mut found = Vec::new();
        if !long && !state && !timer {
            return found;
        }
        let gate = callers.iter().any(|caller| rules.gates.contains(caller));
        let others = callers
            .iter()
            .filter(|&caller| {
                caller != path
                    && !rules.gates.contains(caller)
                    && !has_extension(caller, &rules.units)
            })
            .count();
        for (holds, why) in [
            (state, "keeps state"),
            (timer, "runs on a timer"),
            (gate, "runs in a gate"),
        ] {
            if holds {
                found.push(why.to_owned());
            }
        }
        if others > 0 {
            found.push(format!("other files that call it: {others}"));
        }
        if long && self.tested(name_of(path)) {
            found.push("has tests".to_owned());
        }
        found
    }
}
