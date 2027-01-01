//! How much new logic a change puts into one script.
//!
//! The text is cut into units: each function or method, and the code outside of them. Code lines are compared by unit,
//! so a move, a rename or a rewrite of the same length is not new logic. A new function is, also when something else
//! was deleted to make room for it.

use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

use regex::Regex;

/// A shell function needs its brace on the same line: `name()` alone is a call in Python.
static DEF: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^\s*(?:async\s+)?def\s+(\w+)|^\s*(?:function\s+([\w:.-]+)|([\w:.-]+)\s*\(\)\s*\{)")
        .expect("a constant pattern")
});

/// The name of the code outside of functions.
pub const TOP: &str = "the top level";

/// The code lines of each function of a script, by its name.
pub type Units = BTreeMap<String, Vec<String>>;

/// The function that the line belongs to.
struct Open {
    name: String,
    indent: usize,
    shell: bool,
}

/// Cut a script into its units, each with its code lines: no blank lines, comments or docstrings.
#[must_use]
pub fn units(text: &str) -> Units {
    let mut found = Units::new();
    let mut open: Option<Open> = None;
    let mut docstring: Option<&str> = None;
    for line in text.lines() {
        let code = line.trim();
        if let Some(quote) = docstring {
            if code.contains(quote) {
                docstring = None;
            }
            continue;
        }
        if code.is_empty() || code.starts_with('#') {
            continue;
        }
        if let Some(quote) = [r#"""""#, "'''"]
            .into_iter()
            .find(|&quote| code.starts_with(quote))
        {
            if !code[3..].contains(quote) {
                docstring = Some(quote);
            }
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        let mut ends = false;
        if let Some(unit) = open.as_ref().filter(|unit| indent <= unit.indent) {
            // A Python signature closes at the margin too. The body of a shell function may stand there as well: only
            // its brace ends it.
            ends = if unit.shell {
                code.starts_with('}')
            } else {
                !code.starts_with([')', ']', '}'])
            };
            if ends && !unit.shell {
                open = None;
                ends = false;
            }
        }
        if open.is_none()
            && let Some(def) = DEF.captures(line)
        {
            let shell = def.get(1).is_none();
            let name = (1..=3)
                .find_map(|group| def.get(group))
                .map_or("", |found| found.as_str());
            found
                .entry(name.to_owned())
                .or_default()
                .push(code.to_owned());
            if !(shell && code.ends_with('}')) {
                open = Some(Open {
                    name: name.to_owned(),
                    indent,
                    shell,
                });
            }
            continue;
        }
        let name = open.as_ref().map_or(TOP, |unit| unit.name.as_str());
        found
            .entry(name.to_owned())
            .or_default()
            .push(code.to_owned());
        if ends {
            open = None;
        }
    }
    found
}

/// Code lines that left their place and may turn up elsewhere for free.
#[derive(Debug, Default)]
pub struct Moved(HashMap<String, usize>);

impl Moved {
    /// Add what the units of `old` lost in `new`.
    pub fn add(&mut self, old: &Units, new: &Units) {
        for (name, lines) in old {
            for line in missing(lines, new.get(name).map_or(&[], Vec::as_slice)) {
                *self.0.entry(line.clone()).or_default() += 1;
            }
        }
    }

    fn take(&mut self, line: &str) -> bool {
        let left = self.0.get_mut(line).filter(|left| **left > 0);
        left.map(|left| *left -= 1).is_some()
    }
}

/// The lines of `from` that `other` does not have, counted.
fn missing<'a>(from: &'a [String], other: &[String]) -> Vec<&'a String> {
    let mut have: HashMap<&str, usize> = HashMap::new();
    for line in other {
        *have.entry(line).or_default() += 1;
    }
    let mut found = Vec::new();
    for line in from {
        match have.get_mut(line.as_str()) {
            Some(left) if *left > 0 => *left -= 1,
            _ => found.push(line),
        }
    }
    found
}

/// The units that gained logic, each with how many lines of it, the largest first.
///
/// A unit that was there counts by what it grew, so a rewrite of the same length is a fix. Lines in `moved` are free.
#[must_use]
pub fn added(old: &Units, new: &Units, moved: &mut Moved) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    for (name, lines) in new {
        let before = old.get(name).map_or(&[][..], Vec::as_slice);
        // A unit that did not grow gains nothing, so it must not use up the moved lines of another.
        if lines.len() <= before.len() {
            continue;
        }
        let novel = missing(lines, before)
            .into_iter()
            .filter(|line| !moved.take(line))
            .count();
        let gained = novel.min(lines.len().saturating_sub(before.len()));
        if gained > 0 {
            found.push((name.clone(), gained));
        }
    }
    found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    found
}
