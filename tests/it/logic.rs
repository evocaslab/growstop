use growstop::logic::{Moved, added, units};

fn total(old: &str, new: &str) -> usize {
    let (old, new) = (units(old), units(new));
    let mut moved = Moved::default();
    moved.add(&old, &new);
    added(&old, &new, &mut moved)
        .iter()
        .map(|(_, lines)| lines)
        .sum()
}

#[test]
fn units_leave_out_comments_and_docstrings() {
    let text = "import x\n\n# note\ndef a(\n    b,\n):\n    \"\"\"One.\n\n    More.\n    \"\"\"\n    return b\n\nrun()\n";
    let found = units(text);
    assert_eq!(found["a"], ["def a(", "b,", "):", "return b"]);
    assert_eq!(found["the top level"], ["import x", "run()"]);
}

#[test]
fn a_shell_function_ends_at_its_brace() {
    let found = units("a() {\n  one\nmargin\n}\nfunction b {\n  two\n}\nc() { three; }\na\n");
    assert_eq!(found["a"], ["a() {", "one", "margin", "}"]);
    assert_eq!(found["b"].len(), 3);
    assert_eq!(found["c"].len(), 1);
    assert_eq!(found["the top level"], ["a"]);
}

#[test]
fn a_method_is_a_unit_of_its_own() {
    let found = units(
        "class A:\n    def one(self):\n        return 1\n\n    def two(self):\n        return 2\n",
    );
    assert_eq!(found["one"], ["def one(self):", "return 1"]);
    assert_eq!(found["two"], ["def two(self):", "return 2"]);
}

#[test]
fn a_unit_that_did_not_grow_leaves_moved_lines_for_the_one_that_did() {
    let old = "def alpha():\n    x()\n    y()\ndef beta():\n    one()\n    two()\n";
    let new = "def alpha():\n    one()\n    two()\ndef gamma():\n    one()\n    two()\n";
    assert_eq!(total(old, new), 1, "only the def line of gamma is new");
}

#[test]
fn moves_renames_and_same_length_rewrites_are_free() {
    let old = "def a():\n    one()\n    two()\n    three()\n";
    assert_eq!(
        total(old, "def b():\n    one()\n    two()\n    three()\n"),
        1,
        "only the def line is new"
    );
    assert_eq!(
        total(old, "def a():\n    uno()\n    dos()\n    tres()\n"),
        0
    );
    let split = "def a():\n    one()\n    b()\n\ndef b():\n    two()\n    three()\n";
    assert_eq!(total(old, split), 1);
}

#[test]
fn a_new_function_counts_although_another_was_deleted() {
    let old = "def a():\n    one()\n    two()\n    three()\n";
    assert_eq!(
        total(old, "def b():\n    four()\n    five()\n    six()\n"),
        4
    );
}

#[test]
fn a_parenthesis_after_empty_parens_does_not_swallow_following_functions() {
    let shell = "a() (\n  echo one\n)\nb() {\n  echo two\n}\n";
    let found = units(shell);
    assert_eq!(found["b"], ["b() {", "echo two", "}"]);
    let py = "factory()(x).run()\ndef real():\n    return 1\n";
    let found = units(py);
    assert_eq!(found["real"], ["def real():", "return 1"]);
}
