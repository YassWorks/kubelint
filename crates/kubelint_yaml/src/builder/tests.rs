use super::*;

/// The places `parse_segment` rewrites before it parses `text` a second time.
fn first_rewrite(text: &str) -> Rejected {
    let offsets = ByteOffsets::new(text);
    let out = parse_attempt(text, &offsets, &[]).parse;
    let error = out.errors.first().expect("the parser rejects the text");
    Rejected::from_error(error, text, &offsets, &[]).expect("`kubectl` accepts the text")
}

#[test]
fn one_probe_finds_every_place_in_a_short_text() {
    let text = include_str!("../../tests/fixtures/parse/every_place_in_one_probe.yaml");
    let rejected = first_rewrite(text);
    let escapes: Vec<_> = text.match_indices("\\'").map(|(i, _)| i).collect();
    let [first, _single_quoted, second, _escaped_backslash, third] = escapes[..] else {
        panic!("five candidates in {escapes:?}");
    };
    assert_eq!(rejected.escapes, [first, second, third]);
    let tabs: Vec<_> = text.match_indices('\t').map(|(i, _)| i..i + 1).collect();
    assert_eq!(rejected.tabs, tabs);
}

#[test]
fn a_probe_looks_ahead_as_far_as_the_text_already_parsed() {
    for line in ["k: \"\\'\"\n", "k:\tv\n"] {
        let plain = "é: 1\n".repeat(1000);
        let text = format!("{plain}{}", line.repeat(4000));
        let rejected = first_rewrite(&text);
        let found = rejected.escapes.len().max(rejected.tabs.len());
        let as_far = plain.len() / line.len();
        assert!(
            (as_far..=as_far + 3).contains(&found),
            "{found} places of {line}"
        );
    }
}

#[test]
fn a_probe_that_ends_inside_a_flow_collection_finds_the_places_before_its_end() {
    let entry = format!("  \"é\": \"it\\'s{}\",\n", "\n    long".repeat(20));
    for start in ["{", "- {"] {
        let plain = "  a: 1,\n".repeat(500);
        let text = format!("{start}{plain}{}}}\n", entry.repeat(100));
        let found = first_rewrite(&text).escapes.len();
        assert!(found >= plain.len() / entry.len(), "{found} after {start}");
    }
}

#[test]
fn a_probe_finds_the_places_after_an_anchor_named_with_an_escape() {
    let text = "é: &a\\' v\nb:\tits\nc: *a\\'\nd:\tits\n";
    assert_eq!(first_rewrite(text).tabs.len(), 2);
}

#[test]
fn a_probe_finds_the_places_after_a_comment_that_ends_at_a_lone_carriage_return() {
    // The parser ends a line at `\r`, and comments run on to the `\n`.
    let text = "# é\ra:\tb\rc:\td\re: \"\\'\" # f:\tg\n";
    let rejected = first_rewrite(text);
    assert_eq!((rejected.tabs.len(), rejected.escapes.len()), (2, 1));
}

#[test]
fn a_probe_ends_before_a_directive_with_non_ascii_text() {
    let documents = |directive| {
        let document = "é: \"\\'\"\nb: \"\\'\"\n...\n";
        first_rewrite(&format!("{document}{directive}\n---\n{document}"))
    };
    assert_eq!(documents("%YAML 1.1").escapes.len(), 4);
    assert_eq!(documents("%FOO é").escapes.len(), 2);
}
