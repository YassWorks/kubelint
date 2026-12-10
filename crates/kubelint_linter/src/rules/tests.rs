use std::collections::HashSet;

use kubelint_source::SourceFile;

use super::ALL;
use crate::testing::{check_fixture, fixture_path, read};
use crate::{EnabledRule, Linter};

#[test]
fn fixtures() {
    for &rule in ALL {
        insta::assert_snapshot!(rule.meta().code, check_fixture(rule));
    }
}

#[test]
fn codes_and_names_are_unique_and_well_formed() {
    let mut codes = HashSet::new();
    let mut names = HashSet::new();
    for rule in ALL {
        let meta = rule.meta();
        assert!(codes.insert(meta.code), "duplicate code {}", meta.code);
        assert!(names.insert(meta.name), "duplicate name {}", meta.name);
        assert!(
            meta.code.len() == 6
                && meta.code.starts_with(meta.category.code_prefix())
                && meta.code[2..].bytes().all(|b| b.is_ascii_digit()),
            "{} must be KL + 4 digits in its category's range",
            meta.code
        );
        assert!(
            !meta.name.is_empty()
                && meta
                    .name
                    .bytes()
                    .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-'),
            "{} must be kebab-case",
            meta.name
        );
    }
}

#[test]
fn registry_is_in_code_order() {
    let codes: Vec<_> = ALL.iter().map(|r| r.meta().code).collect();
    assert!(codes.is_sorted(), "{codes:?}");
}

#[test]
fn every_rule_declares_the_fixes_its_fixture_offers() {
    for &rule in ALL {
        let meta = rule.meta();
        let file = SourceFile::new("fixture.yaml", read(&fixture_path(meta)));
        let result = Linter::new(vec![EnabledRule::new(rule)]).lint(&[file]);
        let offered: Vec<_> = result
            .diagnostics
            .iter()
            .filter_map(|diagnostic| Some(diagnostic.fix.as_ref()?.applicability))
            .collect();
        let declared = match meta.fix {
            None => offered.is_empty(),
            Some(fix) => !offered.is_empty() && offered.iter().all(|&offer| offer == fix),
        };
        assert!(
            declared,
            "{} declares {:?} but its fixture offers {offered:?}",
            meta.code, meta.fix
        );
    }
}
