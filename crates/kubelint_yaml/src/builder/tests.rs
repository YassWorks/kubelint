use super::*;

/// The places `parse_segment` rewrites before it parses `text` a second time.
fn first_rewrite(text: &str) -> Rejected {
    let offsets = ByteOffsets::new(text);
    let out = parse_attempt(text, &offsets, &[]).parse;
    let error = out.errors.first().expect("the parser rejects the text");
    let first = Rejected::at(text, error).expect("`kubectl` accepts the text");
    first.with_later(text, &offsets, &[])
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
        let text = format!("{plain}{}", line.repeat(2000));
        let rejected = first_rewrite(&text);
        let found = rejected.escapes.len().max(rejected.tabs.len());
        assert!(
            found >= plain.len() / line.len(),
            "{found} places of {line}"
        );
    }
}

#[test]
fn a_tab_in_a_comment_after_a_lone_carriage_return_stays() {
    // The parser ends a line at `\r`, and comments run on to the `\n`.
    let text = "é: \"\\'\"\n# a\rb: \"\\'\" # c:\td\n";
    assert!(first_rewrite(text).tabs.is_empty());
}
