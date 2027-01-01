//! The three rules, applied to one change.

use std::path::Path;

use jiff::civil::Date;
use serde::Serialize;

use crate::Result;
use crate::config::{Checked, FILE};
use crate::git::{Change, Repo};
use crate::kept::{Uses, has_extension, is_script};
use crate::logic::{Moved, added, units};

/// Which rule refused a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Rule {
    /// A new kept tool, or glue that became one.
    NewKept,
    /// New logic in a script past the line limit.
    NewLogic,
    /// A file past its line limit that is new or grew.
    Size,
}

/// One refusal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Finding {
    /// The file.
    pub path: String,
    /// The rule.
    pub rule: Rule,
    /// What was found.
    pub why: String,
}

/// A file that a rule would refuse and an exception covers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Excepted {
    /// The file.
    pub path: String,
    /// The reason in the configuration.
    pub reason: String,
}

/// The outcome of a check.
#[derive(Debug, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// What is refused.
    pub findings: Vec<Finding>,
    /// What an exception let through.
    pub excepted: Vec<Excepted>,
    /// What the reader should know about the check itself.
    pub notes: Vec<String>,
    /// What to do about a refusal.
    pub advice: String,
}

struct File<'a> {
    change: &'a Change,
    text: String,
    before: Vec<String>,
}

/// Check the checkout at `root` against the branch it lands on.
///
/// # Errors
///
/// When git or the configuration cannot be read: an unknown answer is never a pass.
pub fn check(root: &Path, target: &str, today: Date) -> Result<Report> {
    let repo = Repo::open(root, target)?;
    let own = repo.now(FILE)?;
    let landed = repo.at_target(FILE)?;
    let mut report = Report::default();
    if landed.is_some() && landed != own {
        report.notes.push(format!(
            "{FILE} differs from {target}: the version on {target} decides"
        ));
    }
    let config = Checked::parse(landed.or(own).as_deref().unwrap_or_default())?;
    report.advice.clone_from(&config.config.advice);

    let changes = repo.changes()?;
    let mut before = repo.before(&changes)?;
    let mut moved = Moved::default();
    let mut files = Vec::new();
    for change in &changes {
        let old = before.remove(&change.path).unwrap_or_default();
        let text = if change.deleted {
            None
        } else {
            repo.now(&change.path)?
        };
        if let Some(first) = old
            .first()
            .filter(|first| is_script(&config, &change.path, first))
        {
            moved.add(&units(first), &units(text.as_deref().unwrap_or_default()));
        }
        // A file that equals one of the commits came with a merge: this change did not write it.
        if let Some(text) = text.filter(|text| !old.contains(text) && !config.is_generated(text)) {
            files.push(File {
                change,
                text,
                before: old,
            });
        }
    }

    let mut findings = logic(&config, &files, &mut moved);
    findings.extend(kept(&config, &repo, &files, &mut moved)?);
    findings.extend(files.iter().filter_map(|file| size(&config, file)));
    findings.sort_by(|a, b| a.path.cmp(&b.path));
    for finding in findings {
        match config.excepted(&finding.path, today) {
            Some(reason) => report.excepted.push(Excepted {
                path: finding.path,
                reason: reason.to_owned(),
            }),
            None => report.findings.push(finding),
        }
    }
    report.excepted.dedup();
    Ok(report)
}

fn lines(text: &str) -> usize {
    text.lines().count()
}

fn sum(gained: &[(String, usize)]) -> usize {
    gained.iter().map(|(_, lines)| lines).sum()
}

/// The version a file is compared with: the one nearest to it, so what the target added is not counted.
fn nearest<'a>(file: &'a File<'_>) -> Option<&'a String> {
    let now = units(&file.text);
    file.before
        .iter()
        .min_by_key(|old| sum(&added(&units(old), &now, &mut Moved::default())))
}

fn logic(config: &Checked, files: &[File<'_>], moved: &mut Moved) -> Vec<Finding> {
    let rules = &config.config.scripts;
    let mut found = Vec::new();
    for file in files
        .iter()
        .filter(|file| is_script(config, &file.change.path, &file.text))
    {
        let Some(old) = nearest(file).filter(|old| lines(old) > rules.max_lines) else {
            continue;
        };
        let gained = added(&units(old), &units(&file.text), moved);
        let total = sum(&gained);
        if total > rules.fix_lines {
            let places: Vec<String> = gained
                .iter()
                .take(3)
                .map(|(name, lines)| format!("{name} +{lines}"))
                .collect();
            found.push(Finding {
                path: file.change.path.clone(),
                rule: Rule::NewLogic,
                why: format!(
                    "{total} lines of new logic in a script of {} lines ({}); a fix is at most {}",
                    lines(old),
                    places.join(", "),
                    rules.fix_lines
                ),
            });
        }
    }
    found
}

fn kept(
    config: &Checked,
    repo: &Repo,
    files: &[File<'_>],
    moved: &mut Moved,
) -> Result<Vec<Finding>> {
    let rules = &config.config.scripts;
    // An old script is judged only when it was short and stateless: glue that this change turned into a tool.
    let was_glue = |old: &String| lines(old) < rules.glue_lines && !config.state.is_match(old);
    let scripts: Vec<&File<'_>> = files
        .iter()
        .filter(|file| {
            is_script(config, &file.change.path, &file.text) && file.before.iter().all(was_glue)
        })
        .collect();
    if scripts.is_empty() {
        return Ok(Vec::new()); // the search below reads the whole repo
    }
    let names: Vec<&str> = scripts
        .iter()
        .map(|file| file.change.path.as_str())
        .collect();
    let all = repo.files()?;
    let mut read_err = None;
    let texts = all
        .iter()
        .map_while(|path| match repo.now(path) {
            Ok(text) => Some(text.map(|text| (path.as_str(), text))),
            Err(err) => {
                read_err = Some(err);
                None
            }
        })
        .flatten();
    let uses = Uses::find(config, &names, texts);
    if let Some(err) = read_err {
        return Err(err);
    }
    // A script that a timer ran before this change was a kept tool then, like one with state.
    let mut units_at_target = Vec::new();
    for unit in all.iter().filter(|path| has_extension(path, &rules.units)) {
        if let Some(text) = repo.at_target(unit)? {
            units_at_target.push((unit.as_str(), text));
        }
    }
    let timed = Uses::find(config, &names, units_at_target.into_iter());
    let mut found = Vec::new();
    for file in scripts {
        let path = &file.change.path;
        let reasons = uses.reasons(config, path, &file.text);
        let was_timed = !file.before.is_empty() && !timed.reasons(config, path, "").is_empty();
        if reasons.is_empty() || was_timed {
            continue;
        }
        let new = units(&file.text);
        let old = nearest(file).map(|text| units(text));
        let novel = sum(&added(old.as_ref().unwrap_or(&units("")), &new, moved));
        let (what, passes) = match old {
            Some(_) => ("a short script", novel <= rules.fix_lines),
            // A split moves code: what it adds is less than half of the new file.
            None => (
                "a new script",
                novel <= rules.split_lines && novel * 2 < new.values().map(Vec::len).sum(),
            ),
        };
        if !passes {
            let why = format!(
                "{what} that is now a kept tool ({}), {novel} lines of new logic",
                reasons.join(", ")
            );
            found.push(Finding {
                path: path.clone(),
                rule: Rule::NewKept,
                why,
            });
        }
    }
    Ok(found)
}

fn size(config: &Checked, file: &File<'_>) -> Option<Finding> {
    let limit = config.limit(&file.change.path)?;
    let now = lines(&file.text);
    let was = file.before.iter().map(|text| lines(text)).max();
    if now <= limit || was.is_some_and(|was| now <= was) {
        return None;
    }
    let before = was.map_or_else(|| "new".to_owned(), |was| format!("{was} before"));
    let why = format!("{now} lines ({before}), the limit is {limit}");
    Some(Finding {
        path: file.change.path.clone(),
        rule: Rule::Size,
        why,
    })
}
