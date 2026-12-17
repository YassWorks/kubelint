//! `kubelint check --fix` on files in a temporary directory and on standard input, and
//! files in other encodings than UTF-8.

use std::path::PathBuf;

use assert_cmd::Command;

const FIXABLE: &str = include_str!("fixtures/fix/fixable.yaml");
const UNFIXABLE: &str = include_str!("fixtures/fix/unfixable.yaml");
const ALIASED: &str = include_str!("fixtures/fix/aliased.yaml");
const NO_NEWLINE: &str = include_str!("fixtures/fix/no-newline.yaml");
const SEVERITY_INFO: &str = include_str!("fixtures/fix/kubelint.toml");

/// A temporary directory with `fixable.yaml` and `unfixable.yaml`. Removed on drop.
struct Project(PathBuf);

impl Project {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("kubelint-fix-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("mkdir");
        std::fs::write(root.join("fixable.yaml"), FIXABLE).expect("write");
        std::fs::write(root.join("unfixable.yaml"), UNFIXABLE).expect("write");
        Self(root)
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.0.join(file);
        std::fs::create_dir_all(path.parent().expect("has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    fn write_bytes(&self, file: &str, bytes: &[u8]) {
        std::fs::write(self.0.join(file), bytes).expect("write");
    }

    fn read_bytes(&self, file: &str) -> Vec<u8> {
        std::fs::read(self.0.join(file)).expect("read")
    }

    fn read(&self, file: &str) -> String {
        std::fs::read_to_string(self.0.join(file)).expect("read")
    }

    /// Exit code, stdout and stderr, with the timing left out.
    fn run(&self, args: &[&str], stdin: Option<&str>) -> String {
        let mut cmd = Command::cargo_bin("kubelint").expect("binary is built");
        cmd.current_dir(&self.0)
            .args([
                "check",
                "--color",
                "never",
                "--select",
                "KL0004,KL1009,KL1102",
            ])
            .args(args);
        if let Some(stdin) = stdin {
            cmd.write_stdin(stdin);
        }
        let output = cmd.output().expect("binary runs");
        format!(
            "exit: {}\n--- stdout\n{}--- stderr\n{}",
            output.status.code().unwrap_or(-1),
            without_timing(&String::from_utf8_lossy(&output.stdout)),
            without_timing(&String::from_utf8_lossy(&output.stderr)),
        )
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn without_timing(text: &str) -> String {
    text.lines()
        .map(|line| match line.rfind(" in ") {
            Some(i) if line.contains(" Checked ") => format!("{} in [TIME].\n", &line[..i]),
            _ => format!("{line}\n"),
        })
        .collect()
}

#[test]
fn fix_writes_the_fixed_files_and_reports_what_is_left() {
    let project = Project::new("writes");
    insta::assert_snapshot!(project.run(&["--fix", "."], None));
    insta::assert_snapshot!(project.read("fixable.yaml"));
    assert_eq!(project.read("unfixable.yaml"), UNFIXABLE);
}

#[test]
fn fix_exits_zero_when_nothing_is_left() {
    let project = Project::new("clean");
    let out = project.run(&["--fix", "fixable.yaml"], None);
    assert!(out.starts_with("exit: 0\n"), "{out}");
    let again = project.run(&["--fix", "fixable.yaml"], None);
    assert!(
        again.contains("All checks passed. Checked 1 file"),
        "{again}"
    );
}

#[test]
fn fix_applies_fixes_below_fail_on() {
    let project = Project::new("fail-on");
    std::fs::write(project.0.join("kubelint.toml"), SEVERITY_INFO).expect("write");
    let out = project.run(&["--fix", "--fail-on", "error", "fixable.yaml"], None);
    assert!(out.starts_with("exit: 0\n"), "{out}");
    assert!(out.contains("after fixing 2 findings"), "{out}");
    assert_ne!(project.read("fixable.yaml"), FIXABLE);
}

#[test]
fn without_fix_nothing_is_written() {
    let project = Project::new("check");
    let out = project.run(&["fixable.yaml"], None);
    assert!(out.starts_with("exit: 1\n"), "{out}");
    assert_eq!(project.read("fixable.yaml"), FIXABLE);
}

#[test]
fn fix_on_standard_input_prints_the_fixed_text_and_the_findings_to_stderr() {
    let project = Project::new("stdin");
    insta::assert_snapshot!(project.run(&["--fix", "--format", "json", "-"], Some(FIXABLE)));
}

#[test]
fn fix_on_standard_input_prints_text_without_fixes_unchanged() {
    let project = Project::new("stdin-unchanged");
    let out = project.run(&["--fix", "-"], Some(UNFIXABLE));
    assert!(
        out.starts_with(&format!(
            "exit: 1\n--- stdout\n{UNFIXABLE}--- stderr\nerror[KL1102]"
        )),
        "{out}"
    );
}

#[test]
fn unsafe_fixes_needs_fix_or_diff() {
    let project = Project::new("unsafe");
    let out = project.run(&["--unsafe-fixes", "fixable.yaml"], None);
    assert!(out.starts_with("exit: 2\n"), "{out}");
    assert!(out.contains("--fix"), "{out}");
    assert_eq!(project.read("fixable.yaml"), FIXABLE);
}

#[test]
fn diff_prints_the_fixes_and_writes_nothing() {
    let project = Project::new("diff");
    insta::assert_snapshot!(project.run(&["--diff", "."], None));
    assert_eq!(project.read("fixable.yaml"), FIXABLE);
}

#[test]
fn diff_on_standard_input_names_it() {
    let project = Project::new("diff-stdin");
    let out = project.run(&["--diff", "--unsafe-fixes", "-"], Some(FIXABLE));
    assert!(
        out.starts_with("exit: 1\n--- stdout\n--- <stdin>\n+++ <stdin>\n"),
        "{out}"
    );
}

#[test]
fn diff_exits_zero_when_nothing_would_change() {
    let project = Project::new("diff-clean");
    let out = project.run(&["--diff", "unfixable.yaml"], None);
    assert_eq!(out, "exit: 0\n--- stdout\n--- stderr\nNothing to fix.\n");
}

#[test]
fn diff_names_files_in_subdirectories_and_a_missing_last_newline() {
    let project = Project::new("diff-sub");
    project.write("sub/no-newline.yaml", NO_NEWLINE);
    insta::assert_snapshot!(project.run(&["--diff", "sub", "-"], Some(FIXABLE)));
    assert_eq!(project.read("sub/no-newline.yaml"), NO_NEWLINE);
}

#[test]
fn diff_cannot_be_combined_with_fix_format_or_fail_on() {
    let project = Project::new("diff-fix");
    for other in [
        &["--fix"][..],
        &["--format", "json"],
        &["--fail-on", "error"],
    ] {
        let out = project.run(&[&["--diff", "fixable.yaml"], other].concat(), None);
        assert!(out.starts_with("exit: 2\n"), "{out}");
        assert!(out.contains("cannot be used with"), "{out}");
    }
    assert_eq!(project.read("fixable.yaml"), FIXABLE);
}

#[test]
fn check_marks_findings_with_a_fix_but_not_on_an_alias() {
    let project = Project::new("mark");
    project.write("aliased.yaml", ALIASED);
    insta::assert_snapshot!(project.run(&["fixable.yaml", "aliased.yaml"], None));
}

/// `text` in UTF-16 after a byte order mark.
fn utf16(text: &str, big_endian: bool) -> Vec<u8> {
    std::iter::once('\u{feff}')
        .chain(text.chars())
        .collect::<String>()
        .encode_utf16()
        .flat_map(|unit| {
            if big_endian {
                unit.to_be_bytes()
            } else {
                unit.to_le_bytes()
            }
        })
        .collect()
}

/// The standard output of `kubelint check --fix -` with `stdin`.
fn fix_stdin(stdin: Vec<u8>) -> Vec<u8> {
    let output = Command::cargo_bin("kubelint")
        .expect("binary is built")
        .args(["check", "--select", "KL1009,KL1102", "--fix", "-"])
        .write_stdin(stdin)
        .output()
        .expect("binary runs");
    output.stdout
}

#[test]
fn a_file_that_is_not_utf8_gets_findings_and_the_others_are_checked() {
    let project = Project::new("latin1");
    project.write_bytes(
        "latin1.yaml",
        b"kind: ConfigMap\ndata:\n  dessert: caf\xe9\n",
    );
    insta::assert_snapshot!(project.run(&["."], None));
}

#[test]
fn fix_leaves_a_file_that_is_not_utf8_unchanged() {
    let project = Project::new("latin1-fix");
    let bytes = [FIXABLE.as_bytes(), b"# caf\xe9\n"].concat();
    project.write_bytes("fixable.yaml", &bytes);
    insta::assert_snapshot!(project.run(&["--fix", "fixable.yaml"], None));
    assert_eq!(project.read_bytes("fixable.yaml"), bytes);
    assert_eq!(fix_stdin(bytes.clone()), bytes);
}

#[test]
fn fix_writes_a_utf16_file_back_in_utf16() {
    let utf8 = Project::new("utf16-reference");
    utf8.run(&["--fix", "fixable.yaml"], None);
    let fixed = utf8.read("fixable.yaml");
    for big_endian in [false, true] {
        let project = Project::new(&format!("utf16-{big_endian}"));
        project.write_bytes("fixable.yaml", &utf16(FIXABLE, big_endian));
        insta::assert_snapshot!(project.run(&["--fix", "fixable.yaml"], None));
        assert_eq!(
            project.read_bytes("fixable.yaml"),
            utf16(&fixed, big_endian)
        );
        assert_eq!(
            fix_stdin(utf16(FIXABLE, big_endian)),
            utf16(&fixed, big_endian)
        );
    }
}

#[test]
fn a_lone_surrogate_in_utf16_is_reported_and_blocks_fixes() {
    let project = Project::new("surrogate");
    let mut bytes = utf16(FIXABLE, false);
    bytes.extend([b'#', 0, 0x00, 0xd8, b'\n', 0]);
    project.write_bytes("fixable.yaml", &bytes);
    insta::assert_snapshot!(project.run(&["--fix", "fixable.yaml"], None));
    assert_eq!(project.read_bytes("fixable.yaml"), bytes);
}
