use std::fmt::Write as _;
use std::path::Path;
use std::process::Command;

use growstop::rules::{Report, Rule, check};
use jiff::civil::date;
use tempfile::TempDir;

struct Repo(TempDir);

impl Repo {
    /// A repo with `files` on main, and a new branch checked out.
    fn new(files: &[(&str, &str)]) -> Self {
        let repo = Self(tempfile::tempdir().unwrap());
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write("README.md", "x\n");
        repo.commit(files);
        repo.git(&["switch", "-qc", "work"]);
        repo
    }

    fn path(&self) -> &Path {
        self.0.path()
    }

    fn git(&self, args: &[&str]) {
        let done = Command::new("git")
            .current_dir(self.path())
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            done.status.success(),
            "{args:?}: {}",
            String::from_utf8_lossy(&done.stderr)
        );
    }

    fn write(&self, name: &str, text: &str) {
        let path = self.path().join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }

    fn commit(&self, files: &[(&str, &str)]) {
        for (name, text) in files {
            self.write(name, text);
        }
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", "change", "--allow-empty"]);
    }

    fn check(&self) -> Report {
        check(self.path(), "main", date(2030, 1, 15)).unwrap()
    }

    fn refused(&self) -> Vec<(String, Rule)> {
        self.check()
            .findings
            .into_iter()
            .map(|found| (found.path, found.rule))
            .collect()
    }
}

/// A function of `lines` code lines, its `def` included.
fn function(name: &str, lines: usize) -> String {
    let mut text = format!("def {name}():\n");
    for n in 1..lines {
        writeln!(text, "    {name}_{n}()").unwrap();
    }
    text + "\n\n"
}

fn functions(count: usize) -> String {
    (0..count)
        .map(|n| function(&format!("old{n}"), 8))
        .collect()
}

/// A script of 400 lines.
fn big() -> String {
    functions(40)
}

fn one(path: &str, rule: Rule) -> Vec<(String, Rule)> {
    vec![(path.to_owned(), rule)]
}

#[test]
fn new_logic_in_an_oversized_script_is_refused_also_at_the_same_length() {
    let repo = Repo::new(&[("a.py", &big())]);
    let swapped = big()
        .replace(&function("old1", 8), "")
        .replace(&function("old2", 8), "")
        + &function("extra", 16);
    assert!(swapped.lines().count() <= big().lines().count());
    repo.commit(&[("a.py", &swapped)]);
    assert_eq!(repo.refused(), one("a.py", Rule::NewLogic));
    assert!(repo.check().findings[0].why.contains("extra +16"));
}

#[test]
fn new_logic_cut_into_small_functions_is_counted_together() {
    let repo = Repo::new(&[("a.py", &big())]);
    repo.commit(&[("a.py", &(big() + &function("x", 6) + &function("y", 6)))]);
    assert_eq!(repo.refused(), one("a.py", Rule::NewLogic));
}

#[test]
fn a_fix_a_call_and_a_reorder_pass() {
    let repo = Repo::new(&[("a.py", &big())]);
    let moved = big().replace(&function("old3", 8), "") + &function("old3", 8);
    repo.commit(&[("a.py", &(moved + "run([\"tool\", \"report\"])\n"))]);
    assert_eq!(repo.refused(), []);
}

#[test]
fn a_script_under_the_limit_may_get_logic() {
    let repo = Repo::new(&[("a.py", &function("a", 60))]);
    repo.commit(&[("a.py", &(function("a", 60) + &function("b", 40)))]);
    assert_eq!(repo.refused(), []);
}

#[test]
fn a_new_kept_script_is_refused_and_glue_is_not() {
    let repo = Repo::new(&[]);
    repo.commit(&[
        ("lone.py", &function("a", 60)),
        ("glue.sh", "echo hi\n"),
        ("run.just", "x:\n  glue.sh\n"),
    ]);
    assert_eq!(
        repo.refused(),
        [],
        "nothing uses the long one, the used one is short"
    );
    repo.commit(&[("run.just", "x:\n  lone.py\n")]);
    assert_eq!(repo.refused(), one("lone.py", Rule::NewKept));
}

#[test]
fn state_a_timer_and_tests_make_a_tool() {
    let repo = Repo::new(&[]);
    repo.commit(&[
        ("state.py", "open('log.jsonl')\n"),
        ("tick.sh", "echo hi\n"),
        ("tick.service", "ExecStart=/x/tick.sh\n"),
        ("tested.py", &function("a", 60)),
        ("test_tested.py", "import tested\n"),
    ]);
    let names: Vec<String> = repo.refused().into_iter().map(|(path, _)| path).collect();
    assert_eq!(names, ["state.py", "tested.py", "tick.sh"]);
}

#[test]
fn a_script_that_already_ran_on_a_timer_is_not_new_as_a_tool() {
    let repo = Repo::new(&[
        ("tick.sh", "echo hi\n"),
        ("tick.service", "ExecStart=/x/tick.sh\n"),
    ]);
    let eleven_more =
        "echo 0\necho 1\necho 2\necho 3\necho 4\necho 5\necho 6\necho 7\necho 8\necho 9\necho 10\n";
    repo.commit(&[("tick.sh", &format!("echo hi\n{eleven_more}"))]);
    assert_eq!(repo.refused(), []);
}

#[test]
fn every_test_name_of_a_script_counts_as_tests() {
    for test in [
        "test_a.py",
        "tests/a_test.py",
        "tests/a_tests.py",
        "a.test.py",
    ] {
        let repo = Repo::new(&[]);
        repo.commit(&[("a.py", &function("a", 60)), (test, "run()\n")]);
        assert_eq!(repo.refused(), one("a.py", Rule::NewKept), "{test}");
    }
}

#[test]
fn glue_that_becomes_a_tool_is_refused() {
    let repo = Repo::new(&[("a.py", "run()\n"), ("run.just", "x:\n  a.py\n")]);
    repo.commit(&[("a.py", &(function("a", 60) + "run()\n"))]);
    assert_eq!(repo.refused(), one("a.py", Rule::NewKept));
}

#[test]
fn a_split_passes_and_a_copy_does_not() {
    let part = functions(10);
    let used = ("run.just", "x:\n  part.py\n");
    let repo = Repo::new(&[("a.py", &big())]);
    repo.commit(&[
        ("a.py", &big().replace(&part, "import part\n")),
        ("part.py", &part),
        used,
    ]);
    assert_eq!(repo.refused(), []);
    let repo = Repo::new(&[("a.py", &big())]);
    repo.commit(&[("part.py", &part), used]);
    assert_eq!(repo.refused(), one("part.py", Rule::NewKept));
}

#[test]
fn a_renamed_script_is_not_new() {
    let repo = Repo::new(&[("a.py", &big()), ("run.just", "x:\n  a.py b.py\n")]);
    repo.git(&["mv", "a.py", "b.py"]);
    repo.commit(&[]);
    assert_eq!(repo.refused(), []);
}

const SIZE: &str =
    "[[size]]\npath = \"**/*.rs\"\nmax_lines = 5\n\n[[size]]\npath = \"big/**\"\nmax_lines = 20\n";

#[test]
fn a_file_past_its_limit_may_only_shrink() {
    let lines = |n: usize| "x\n".repeat(n);
    let repo = Repo::new(&[
        ("growstop.toml", SIZE),
        ("a.rs", &lines(9)),
        ("b.rs", &lines(9)),
    ]);
    repo.commit(&[
        ("a.rs", &lines(8)),
        ("b.rs", &lines(10)),
        ("c.rs", &lines(6)),
        ("big/d.rs", &lines(20)),
    ]);
    assert_eq!(
        repo.refused(),
        [
            ("b.rs".to_owned(), Rule::Size),
            ("c.rs".to_owned(), Rule::Size)
        ]
    );
}

#[test]
fn a_change_cannot_excuse_itself() {
    let excuse =
        |until: &str| format!("[[exception]]\npath = \"a.py\"\nreason = \"vendored\"\n{until}");
    let new = [("a.py", "open('x.db')\n")];
    let repo = Repo::new(&[("growstop.toml", "")]);
    repo.commit(&new);
    repo.commit(&[("growstop.toml", &excuse(""))]);
    assert_eq!(repo.refused(), one("a.py", Rule::NewKept));
    assert_eq!(repo.check().notes.len(), 1);

    let repo = Repo::new(&[("growstop.toml", &excuse("until = \"2030-01-15\"\n"))]);
    repo.commit(&new);
    assert_eq!(repo.check().excepted[0].reason, "vendored");
    assert_eq!(repo.refused(), []);

    let repo = Repo::new(&[("growstop.toml", &excuse("until = \"2030-01-14\"\n"))]);
    repo.commit(&new);
    assert_eq!(
        repo.refused(),
        one("a.py", Rule::NewKept),
        "it ended yesterday"
    );
}

#[test]
fn what_a_merge_of_the_target_brings_is_not_ours() {
    let repo = Repo::new(&[("a.py", &big())]);
    repo.commit(&[("mine.txt", "x\n")]);
    repo.git(&["switch", "-q", "main"]);
    repo.commit(&[
        ("a.py", &(big() + &function("theirs", 30))),
        ("state.py", "open('x.db')\n"),
    ]);
    repo.git(&["switch", "-q", "work"]);
    repo.git(&["merge", "-q", "--no-commit", "--no-ff", "main"]);
    assert_eq!(repo.refused(), []);
    repo.write(
        "a.py",
        &(big() + &function("theirs", 30) + &function("ours", 30)),
    );
    assert_eq!(repo.refused(), one("a.py", Rule::NewLogic));
    assert!(!repo.check().findings[0].why.contains("theirs"));
}

#[test]
fn no_answer_is_not_a_pass() {
    let repo = Repo::new(&[]);
    let today = date(2030, 1, 15);
    assert!(check(repo.path(), "no-such-branch", today).is_err());
    repo.commit(&[("growstop.toml", "unknown = 1\n")]);
    assert!(check(repo.path(), "main", today).is_err());
    repo.commit(&[(
        "growstop.toml",
        "[[exception]]\npath = \"a\"\nreason = \" \"\n",
    )]);
    assert!(
        check(repo.path(), "main", today)
            .unwrap_err()
            .to_string()
            .contains("no reason")
    );
}

#[test]
fn the_command_says_what_to_do_and_exits_with_the_answer() {
    let run = |repo: &Repo, base: &str| {
        let done = Command::new(env!("CARGO_BIN_EXE_growstop"))
            .args(["check", "--base", base, "--root"])
            .arg(repo.path())
            .output()
            .unwrap();
        (done.status.code(), String::from_utf8(done.stdout).unwrap())
    };
    let repo = Repo::new(&[("growstop.toml", "advice = \"write it in Rust\"\n")]);
    assert_eq!(
        run(&repo, "main"),
        (Some(0), "growstop: nothing refused\n".to_owned())
    );
    repo.commit(&[("a.py", "open('x.db')\n")]);
    let (code, text) = run(&repo, "main");
    assert_eq!(code, Some(1));
    assert!(
        text.contains("refused: a.py") && text.ends_with("1 refused; write it in Rust\n"),
        "{text}"
    );
    assert_eq!(run(&repo, "nope").0, Some(2));
}

#[test]
fn the_json_carries_its_schema_version() {
    let repo = Repo::new(&[("a.txt", "")]);
    repo.commit(&[("a.py", "open('x.db')\n")]);
    let done = Command::new(env!("CARGO_BIN_EXE_growstop"))
        .args(["check", "--json", "--base", "main", "--root"])
        .arg(repo.path())
        .output()
        .unwrap();
    let json: serde_json::Value = serde_json::from_slice(&done.stdout).unwrap();
    assert_eq!(json["schema_version"], 1);
    assert_eq!(json["findings"][0]["path"], "a.py");
    assert_eq!(json["findings"][0]["rule"], "new-kept");
}

#[test]
fn a_hostile_checkout_runs_nothing() {
    let repo = Repo::new(&[
        ("a.py", "a = 1\n"),
        (".gitattributes", "*.py filter=evil diff=evil\n"),
    ]);
    let mark = repo.path().join("ran");
    let run = format!("touch {}; cat", mark.display());
    for key in [
        "core.fsmonitor",
        "filter.evil.clean",
        "filter.evil.process",
        "diff.evil.textconv",
        "diff.external",
    ] {
        repo.git(&["config", key, &run]);
    }
    std::fs::write(repo.path().join("a.py"), "b = 2\n").unwrap();
    let _ = std::fs::remove_file(&mark);
    assert_eq!(repo.refused(), []);
    assert!(!mark.exists());
}

#[test]
fn checking_from_a_subdirectory_checks_the_whole_repo() {
    let repo = Repo::new(&[("sub/keep.txt", "x\n"), ("growstop.toml", SIZE)]);
    let big_rs = "x\n".repeat(6);
    repo.commit(&[("sub/a.py", "open('x.db')\n"), ("big.rs", &big_rs)]);
    let sub = repo.path().join("sub");
    let report = check(&sub, "main", date(2030, 1, 15)).unwrap();
    let refused: Vec<(String, Rule)> = report
        .findings
        .into_iter()
        .map(|found| (found.path, found.rule))
        .collect();
    let expected = [
        ("big.rs".to_owned(), Rule::Size),
        ("sub/a.py".to_owned(), Rule::NewKept),
    ];
    assert_eq!(refused, expected);
}

#[test]
fn a_filter_name_with_equals_cannot_run_a_command() {
    let repo = Repo::new(&[("a.py", "a = 1\n"), (".gitattributes", "*.py filter=a=b\n")]);
    let mark = repo.path().join("ran");
    let run = format!("touch {}; cat", mark.display());
    repo.git(&["config", "filter.a=b.clean", &run]);
    std::fs::write(repo.path().join("a.py"), "b = 2\n").unwrap();
    let _ = std::fs::remove_file(&mark);
    assert!(check(repo.path(), "main", date(2030, 1, 15)).is_err());
    assert!(!mark.exists());
}

#[cfg(unix)]
#[test]
fn unreadable_config_is_not_silently_ignored() {
    use std::fs::{Permissions, set_permissions};
    use std::os::unix::fs::PermissionsExt as _;

    let repo = Repo::new(&[]);
    repo.write("growstop.toml", "");
    let config = repo.path().join("growstop.toml");
    let mode = Permissions::from_mode;
    set_permissions(&config, mode(0o000)).unwrap();
    let unreadable = std::fs::read(&config).is_err();
    let outcome = check(repo.path(), "main", date(2030, 1, 15));
    set_permissions(&config, mode(0o644)).unwrap();
    if unreadable {
        assert!(outcome.is_err());
    }
}

#[cfg(unix)]
#[test]
fn a_path_with_a_line_break_is_an_error() {
    let repo = Repo::new(&[]);
    repo.commit(&[("a\nb.py", "x = 1\n")]);
    let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
    assert!(err.to_string().contains("line break"), "{err}");
}

#[test]
fn unrelated_histories_are_an_error() {
    let repo = Repo::new(&[]);
    repo.git(&["switch", "-q", "--orphan", "other"]);
    repo.commit(&[("a.py", "x = 1\n")]);
    let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
    assert!(err.to_string().contains("merge-base"), "{err}");
}

#[test]
fn invalid_exception_until_date_is_an_error() {
    let repo = Repo::new(&[]);
    let config = "[[exception]]\npath = \"a.py\"\nreason = \"vendored\"\nuntil = \"2030-02-30\"\n";
    repo.commit(&[("growstop.toml", config)]);
    let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
    assert!(err.to_string().contains("until of a.py"), "{err}");
}

#[test]
fn invalid_script_regex_in_config_is_an_error() {
    let repo = Repo::new(&[]);
    let today = date(2030, 1, 15);
    repo.commit(&[("growstop.toml", "[scripts]\nstate = \"[\"\n")]);
    let err = check(repo.path(), "main", today).unwrap_err();
    assert!(err.to_string().contains("scripts.state"), "{err}");
    repo.commit(&[("growstop.toml", "[scripts]\ntests = \"(\"\n")]);
    let err = check(repo.path(), "main", today).unwrap_err();
    assert!(err.to_string().contains("scripts.tests"), "{err}");
}

#[test]
fn invalid_glob_in_config_is_an_error() {
    let repo = Repo::new(&[]);
    for config in [
        "[[size]]\npath = \"[\"\nmax_lines = 10\n",
        "[[exception]]\npath = \"[\"\nreason = \"vendored\"\n",
    ] {
        repo.commit(&[("growstop.toml", config)]);
        let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
        assert!(err.to_string().contains("growstop.toml: "), "{err}");
    }
}

/// Takes the read permission away. Such a file can still be listed and measured, not read.
#[cfg(unix)]
fn lock(repo: &Repo, name: &str) {
    use std::os::unix::fs::PermissionsExt as _;
    let none = std::fs::Permissions::from_mode(0o0);
    std::fs::set_permissions(repo.path().join(name), none).unwrap();
}

#[cfg(unix)]
#[test]
fn unreadable_changed_file_is_an_error() {
    let repo = Repo::new(&[("notes.txt", "a\n")]);
    // A new size, so git lists the change without reading the file.
    repo.write("notes.txt", "a longer text\n");
    lock(&repo, "notes.txt");
    let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
    assert!(err.to_string().contains("cannot read notes.txt"), "{err}");
}

#[cfg(unix)]
#[test]
fn unreadable_tracked_file_stops_the_search_for_callers() {
    let repo = Repo::new(&[("notes.txt", "a\n")]);
    // Not a change, so only the search of the whole repo for a new script's callers reads it.
    repo.git(&["update-index", "--assume-unchanged", "notes.txt"]);
    lock(&repo, "notes.txt");
    repo.write("tool.py", "print(1)\n");
    repo.git(&["add", "tool.py"]);
    let err = check(repo.path(), "main", date(2030, 1, 15)).unwrap_err();
    assert!(err.to_string().contains("cannot read notes.txt"), "{err}");
}
