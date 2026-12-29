use kubelint_linter::rules::reliability::AutoscaledReplicas;
use kubelint_linter::{EnabledRule, Linter};
use kubelint_source::{FileId, SourceFile};

const AUTOSCALER: &str = include_str!("../resources/test/autoscaled_replicas/autoscaler.yaml");
const DEPLOYMENT: &str = include_str!("../resources/test/autoscaled_replicas/deployment.yaml");

#[test]
fn an_autoscaler_counts_only_in_the_file_of_its_target() {
    let files = [
        SourceFile::new("autoscaler.yaml", AUTOSCALER),
        SourceFile::new("deployment.yaml", DEPLOYMENT),
        SourceFile::new("both.yaml", format!("{AUTOSCALER}---\n{DEPLOYMENT}")),
    ];
    let diagnostics = Linter::new(vec![EnabledRule::new(&AutoscaledReplicas)])
        .lint(&files)
        .diagnostics;
    let [diagnostic] = diagnostics.as_slice() else {
        panic!("expected one finding: {diagnostics:?}");
    };
    assert_eq!(diagnostic.primary.file, FileId(2));
    assert_eq!(diagnostic.secondary[0].file, FileId(2));
}
