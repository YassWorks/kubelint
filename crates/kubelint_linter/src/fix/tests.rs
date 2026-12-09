use kubelint_diagnostics::{Applicability, Diagnostic, Edit, Fix, Label, Severity};
use kubelint_source::{FileId, TextRange};

use super::{apply, overlaps};

fn range(start: u32, end: u32) -> TextRange {
    TextRange::new(start.into(), end.into())
}

#[test]
fn overlapping_edits() {
    let cases = [
        ((0, 2), (1, 3), true),
        ((0, 2), (0, 2), true),
        ((0, 4), (1, 2), true),
        ((2, 2), (2, 2), true),
        ((2, 2), (1, 3), true),
        ((0, 2), (2, 4), false),
        ((2, 2), (2, 4), false),
        ((2, 2), (0, 2), false),
        ((1, 1), (2, 2), false),
    ];
    for ((a0, a1), (b0, b1), expected) in cases {
        let (a, b) = (range(a0, a1), range(b0, b1));
        assert_eq!(overlaps(a, b), expected, "{a:?} {b:?}");
        assert_eq!(overlaps(b, a), expected, "{b:?} {a:?}");
    }
}

fn fixed(
    code: &'static str,
    applicability: Applicability,
    edits: &[(u32, u32, &str)],
) -> Diagnostic {
    let edits = edits
        .iter()
        .map(|&(start, end, replacement)| Edit {
            range: range(start, end),
            replacement: replacement.to_owned(),
        })
        .collect();
    Diagnostic::new(
        code,
        Severity::Warning,
        "m",
        Label::new(FileId(0), range(0, 0)),
    )
    .with_fix(Fix {
        applicability,
        edits,
    })
}

#[test]
fn a_pass_takes_each_fix_whole_or_not_at_all() {
    let diagnostics = [
        fixed("KL9001", Applicability::Safe, &[(0, 1, "A"), (4, 5, "E")]),
        fixed("KL9002", Applicability::Safe, &[(2, 3, "C"), (4, 5, "!")]),
        fixed("KL9003", Applicability::Safe, &[(2, 2, "<"), (3, 3, ">")]),
        Diagnostic::new(
            "KL9004",
            Severity::Warning,
            "m",
            Label::new(FileId(0), range(0, 0)),
        ),
        fixed("KL9005", Applicability::Unsafe, &[(5, 6, "F")]),
    ];
    assert_eq!(
        apply("abcdef", &diagnostics, Applicability::Safe),
        Some(("Ab<c>dEf".to_owned(), vec![0, 2]))
    );
    assert_eq!(
        apply("abcdef", &diagnostics, Applicability::Unsafe),
        Some(("Ab<c>dEF".to_owned(), vec![0, 2, 4]))
    );
}

#[test]
fn a_pass_skips_edits_outside_the_text() {
    let diagnostics = [
        fixed("KL9001", Applicability::Safe, &[(1, 9, "")]),
        fixed("KL9002", Applicability::Safe, &[(1, 2, "")]),
        fixed("KL9003", Applicability::Safe, &[(0, 2, "x")]),
    ];
    assert_eq!(
        apply("é!", &diagnostics, Applicability::Safe),
        Some(("x!".to_owned(), vec![2]))
    );
    assert_eq!(apply("", &diagnostics[..2], Applicability::Safe), None);
}

#[test]
fn a_fix_whose_edits_overlap_or_that_has_none_is_skipped() {
    let diagnostics = [
        fixed("KL9001", Applicability::Safe, &[(0, 2, "X"), (1, 3, "Y")]),
        fixed("KL9002", Applicability::Safe, &[]),
        fixed("KL9003", Applicability::Safe, &[(1, 2, "B")]),
    ];
    assert_eq!(
        apply("abc", &diagnostics, Applicability::Safe),
        Some(("aBc".to_owned(), vec![2]))
    );
    assert_eq!(apply("abc", &diagnostics[..2], Applicability::Safe), None);
}
