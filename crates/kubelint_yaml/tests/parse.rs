//! Snapshot tests of the builder. Every input contains non-ASCII text before the
//! interesting nodes, so character-to-byte conversion is exercised.

use kubelint_yaml::{Document, parse};

fn dump(text: &str) -> String {
    let parse = parse(text);
    let errors = parse
        .errors
        .iter()
        .map(|e| format!("error {:?} at {}\n", e.message, u32::from(e.range.start())));
    let aliased = parse.aliased.iter().map(|r| format!("aliased {r:?}\n"));
    parse
        .documents
        .iter()
        .map(Document::dump)
        .chain(errors)
        .chain(aliased)
        .collect()
}

#[test]
fn block_mapping_with_non_ascii() {
    insta::assert_snapshot!(dump("name: \"é\"\nkind: Pod\nnote: ünï\n"));
}

#[test]
fn nested_block_collections() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/nested_block_collections.yaml"
    )));
}

#[test]
fn flow_collections() {
    insta::assert_snapshot!(dump("é: [80, 9]\nm: {d: e, f: []}\n"));
}

#[test]
fn block_scalars() {
    insta::assert_snapshot!(dump(include_str!("fixtures/parse/block_scalars.yaml")));
}

#[test]
fn quoted_scalars() {
    insta::assert_snapshot!(dump("é: 'one'\nb: \"t\\u00e9\"\n"));
}

#[test]
fn quoted_scalars_end_at_their_closing_quote() {
    insta::assert_snapshot!(dump(
        "é: 'it''s' # c\nb: \"q\\\"#\"  # d\nc: [ 'x' , \"y\" ]\n"
    ));
}

#[test]
fn tabs_after_a_colon_separate_the_value() {
    insta::assert_snapshot!(dump(include_str!("fixtures/parse/tabs_after_a_colon.yaml")));
}

#[test]
fn tabs_after_a_colon_inside_scalars_and_comments_stay() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/tabs_after_a_colon_in_scalars.yaml"
    )));
}

#[test]
fn double_quoted_scalars_accept_escaped_single_quotes() {
    // Like libyaml and `go-yaml`, `\'` reads as `'`. `\q` stays an unknown escape.
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/escaped_single_quotes.yaml"
    )));
}

#[test]
fn escapes_and_tabs_are_rewritten_only_where_the_parser_rejects_them() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/escapes_and_tabs_mixed.yaml"
    )));
}

#[test]
fn a_tab_in_a_quoted_string_of_a_long_flow_collection_stays() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/probe_ends_in_a_flow_collection.yaml"
    )));
}

#[test]
fn escapes_after_a_directive_with_non_ascii_text_are_told_from_plain_text() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/directive_with_non_ascii_text.yaml"
    )));
}

#[test]
fn escapes_after_a_comment_between_an_anchor_and_its_value_are_told_from_bells() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/comments_before_a_quoted_value.yaml"
    )));
}

#[test]
fn missing_values_are_null() {
    // `.editorconfig` would trim the trailing space after `-` in a fixture file.
    insta::assert_snapshot!(dump("é:\nb: ~\nc:\n- \n"));
}

#[test]
fn flow_keys_without_a_colon_have_null_values() {
    insta::assert_snapshot!(dump("é: {a}\nb: [{c, d: 1}, {? e}]\n"));
}

#[test]
fn comments_between_a_tag_or_an_anchor_and_the_value() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/comments_after_tags_and_anchors.yaml"
    )));
}

#[test]
fn anchors_and_aliases() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/anchors_and_aliases.yaml"
    )));
}

#[test]
fn explicit_tags() {
    insta::assert_snapshot!(dump(include_str!("fixtures/parse/explicit_tags.yaml")));
}

#[test]
fn values_that_do_not_match_their_tag_are_errors() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/values_that_do_not_match_their_tag.yaml"
    )));
}

#[test]
fn multiple_documents_and_empty_ones() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/multiple_documents_and_empty_ones.yaml"
    )));
}

#[test]
fn empty_input_has_no_documents() {
    assert!(parse("").documents.is_empty());
}

#[test]
fn error_keeps_earlier_documents() {
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/error_keeps_earlier_documents.yaml"
    )));
}

#[test]
fn error_position_is_a_byte_offset() {
    let parse = parse("é: [1\n");
    assert_eq!(parse.errors.len(), 1);
    let at = u32::from(parse.errors[0].range.start());
    // The error is after the 2-byte `é`, so a character index would be smaller.
    assert!(at >= 7, "error at {at}");
}

#[test]
fn tabs_before_a_block_sequence_stay_an_error() {
    // kubectl rejects this too: "block sequence entries are not allowed in this context".
    assert_eq!(parse("a:\t- x\n").errors.len(), 1);
    assert_eq!(parse("a: x:\ty\n").errors.len(), 1);
}

#[test]
fn error_resumes_at_the_next_document_marker() {
    // The second and fourth documents are broken; `----` and `---x` are not markers, so
    // the fourth document runs until `--- # é` and recovery resumes there.
    insta::assert_snapshot!(dump(include_str!(
        "fixtures/parse/error_resumes_at_the_next_document_marker.yaml"
    )));
}

#[test]
fn an_error_on_the_line_of_a_document_marker_is_reported_once() {
    let parse = parse("é: 1\n--- {k: !!int x}\n--- @\n---\nb: 2\n");
    assert_eq!(parse.errors.len(), 2);
    assert_eq!(parse.documents.len(), 2);
}

#[test]
fn error_in_the_last_document_stops_parsing() {
    let parse = parse(include_str!(
        "fixtures/parse/error_in_the_last_document_stops_parsing.yaml"
    ));
    assert_eq!(parse.documents.len(), 1);
    assert_eq!(parse.errors.len(), 1);
}

#[test]
fn every_broken_document_reports_one_error() {
    let parse = parse(include_str!(
        "fixtures/parse/every_broken_document_reports_one_error.yaml"
    ));
    assert_eq!(parse.errors.len(), 2);
    assert_eq!(parse.documents.len(), 1);
    let starts: Vec<u32> = parse
        .errors
        .iter()
        .map(|e| e.range.start().into())
        .collect();
    assert!(starts.is_sorted() && starts[1] >= 5, "{starts:?}");
}

#[test]
fn aliased_ranges_after_a_broken_document_are_in_file_offsets() {
    let text = "a: [é\n---\nb: &x 1\nc: *x\nd: &unused 2\n";
    let parse = parse(text);
    assert_eq!(parse.errors.len(), 1);
    let aliased: Vec<&str> = parse.aliased.iter().map(|&r| &text[r]).collect();
    assert_eq!(aliased, ["1"]);
}

#[test]
fn aliased_ranges_survive_the_tab_rewrite() {
    let text = "a:\t&x wéb\nb: *x\n";
    let parse = parse(text);
    assert!(parse.errors.is_empty());
    let aliased: Vec<&str> = parse.aliased.iter().map(|&r| &text[r]).collect();
    assert_eq!(aliased, ["wéb"]);
}
