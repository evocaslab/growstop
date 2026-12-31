use std::path::Path;

/// The source files that contain one of `words`.
fn files_with(words: &[&str]) -> Vec<String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .filter(|path| {
            let text = std::fs::read_to_string(path).unwrap();
            words.iter().any(|word| text.contains(word))
        })
        .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    found.sort();
    found
}

#[test]
fn only_git_rs_starts_programs_and_reads_files() {
    assert_eq!(
        files_with(&["process::Command", "Command::new", "process::{"]),
        ["git.rs"]
    );
    assert_eq!(files_with(&["std::fs", "File::"]), ["git.rs"]);
}

#[test]
fn nothing_uses_the_network() {
    assert_eq!(
        files_with(&["std::net", "TcpStream", "UdpSocket"]),
        Vec::<String>::new()
    );
}
