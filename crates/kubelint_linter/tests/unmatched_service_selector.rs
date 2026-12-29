use kubelint_diagnostics::Diagnostic;
use kubelint_linter::rules::reliability::UnmatchedServiceSelector;
use kubelint_linter::{EnabledRule, Linter};
use kubelint_source::{FileId, SourceFile};

const SERVICE: &str = include_str!("../resources/test/unmatched_service_selector/service.yaml");
const DEPLOYMENT: &str =
    include_str!("../resources/test/unmatched_service_selector/deployment.yaml");
const SILENCING: &str = include_str!("../resources/test/unmatched_service_selector/silencing.yaml");
const UNRELATED: &str = include_str!("../resources/test/unmatched_service_selector/unrelated.yaml");

fn lint(files: &[SourceFile]) -> Vec<Diagnostic> {
    Linter::new(vec![EnabledRule::new(&UnmatchedServiceSelector)])
        .lint(files)
        .diagnostics
}

fn lint_with(document: &str) -> Vec<Diagnostic> {
    let text = format!("{SERVICE}---\n{DEPLOYMENT}---\n{document}");
    lint(&[SourceFile::new("web.yaml", text)])
}

#[test]
fn a_workload_counts_only_in_the_file_of_the_service() {
    let files = [
        SourceFile::new("service.yaml", SERVICE),
        SourceFile::new("deployment.yaml", DEPLOYMENT),
        SourceFile::new("both.yaml", format!("{SERVICE}---\n{DEPLOYMENT}")),
    ];
    let diagnostics = lint(&files);
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one finding: {diagnostics:?}");
    };
    assert_eq!(diagnostic.primary.file, FileId(2));
    assert_eq!(diagnostic.secondary[0].file, FileId(2));
}

#[test]
fn an_object_that_can_add_pods_or_labels_silences_the_file() {
    for document in SILENCING.split("---\n") {
        assert!(
            lint_with(document).is_empty(),
            "reported next to {document}"
        );
    }
}

#[test]
fn other_objects_do_not_silence_the_file() {
    for document in UNRELATED.split("---\n") {
        assert_eq!(lint_with(document).len(), 1, "silent next to {document}");
    }
}
