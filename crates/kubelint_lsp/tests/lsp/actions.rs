//! Code actions: each finding's fix and a suppression comment, as quick fixes, and the
//! action that applies every safe fix.

use serde_json::{Value, json};

use crate::client::Client;

const ACTIONS: &str = include_str!("../fixtures/actions.yaml");
const COMMENTS: &str = include_str!("../fixtures/comments.yaml");
const SELECT: &str = include_str!("../fixtures/actions.toml");

const FIX_ALL: &str = "Fix every finding with a safe fix (kubelint)";

/// Every line of the fixtures.
fn everything() -> Value {
    json!({"start": {"line": 0, "character": 0}, "end": {"line": 99, "character": 0}})
}

fn opened(name: &str, text: &str) -> Client {
    let mut client = Client::start(name, &[("kubelint.toml", SELECT)], &[]);
    client.open("pod.yaml", "yaml", text);
    client.receive();
    client
}

/// The code actions for `range`, as the server answered them.
fn actions(client: &mut Client, range: &Value, only: Option<&[&str]>) -> Value {
    let mut context = json!({"diagnostics": []});
    if let Some(only) = only {
        context["only"] = json!(only);
    }
    let uri = client.uri("pod.yaml");
    let params = json!({"textDocument": {"uri": uri}, "range": range, "context": context});
    client.request("textDocument/codeAction", params);
    client.receive()
}

fn titles(response: &Value) -> Vec<&str> {
    (response["result"]
        .as_array()
        .expect("a list of actions")
        .iter())
    .map(|action| action["title"].as_str().expect("a title"))
    .collect()
}

fn published_codes(published: &Value) -> Vec<String> {
    (published["params"]["diagnostics"]
        .as_array()
        .expect("a list")
        .iter())
    .map(|diagnostic| diagnostic["code"].as_str().expect("a code").to_owned())
    .collect()
}

/// `text` with `edits` applied, their positions in UTF-16 code units.
fn apply(text: &str, edits: &[Value]) -> String {
    let offset = |position: &Value| {
        let line = usize::try_from(position["line"].as_u64().expect("a line")).expect("small");
        let mut units = position["character"].as_u64().expect("a character");
        let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
        let column: usize = (text[start..].chars())
            .take_while(|c| {
                let fits = units > 0;
                units = units.saturating_sub(c.len_utf16() as u64);
                fits
            })
            .map(char::len_utf8)
            .sum();
        start + column
    };
    let mut edits: Vec<_> = (edits.iter())
        .map(|edit| {
            let range = &edit["range"];
            let text = edit["newText"].as_str().expect("new text");
            (offset(&range["start"]), offset(&range["end"]), text)
        })
        .collect();
    edits.sort_by_key(|&(start, ..)| std::cmp::Reverse(start));
    let mut text = text.to_owned();
    for (start, end, new_text) in edits {
        text.replace_range(start..end, new_text);
    }
    text
}

#[test]
fn offers_a_fix_and_a_comment_for_each_finding() {
    let mut client = opened("actions", ACTIONS);
    actions(&mut client, &everything(), None);
    insta::assert_snapshot!(client.finish());
}

#[test]
fn offers_only_the_actions_of_findings_in_the_range() {
    let mut client = opened("range", ACTIONS);
    let value =
        json!({"start": {"line": 11, "character": 20}, "end": {"line": 11, "character": 20}});
    let response = actions(&mut client, &value, None);
    assert_eq!(
        titles(&response),
        [
            "Fix non-string-env-value (KL1009)",
            "Disable non-string-env-value (KL1009) for this line",
            FIX_ALL,
        ]
    );
    let no_findings =
        json!({"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 3}});
    assert_eq!(titles(&actions(&mut client, &no_findings, None)), [FIX_ALL]);
    client.finish();
}

#[test]
fn offers_nothing_when_quick_fixes_are_not_wanted() {
    let mut client = opened("only", ACTIONS);
    let refactor = actions(&mut client, &everything(), Some(&["refactor"]));
    assert!(titles(&refactor).is_empty());
    let quick_fixes = actions(&mut client, &everything(), Some(&["quickfix"]));
    assert_eq!(titles(&quick_fixes).len(), 10);
    client.finish();
}

#[test]
fn the_fix_and_the_comment_remove_their_findings() {
    let mut client = opened("apply", ACTIONS);
    let response = actions(&mut client, &everything(), None);
    let uri = client.uri("pod.yaml").to_string();
    let chosen = [
        "Fix non-string-env-value (KL1009)",
        "Disable unpinned-image-tag (KL3003) for this line",
    ];
    let edits: Vec<Value> = (response["result"].as_array().expect("actions").iter())
        .filter(|action| chosen.contains(&action["title"].as_str().expect("a title")))
        .flat_map(|action| {
            action["edit"]["changes"][&uri]
                .as_array()
                .expect("edits")
                .clone()
        })
        .collect();
    let text = apply(ACTIONS, &edits);
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": text}],
        }),
    );
    assert_eq!(published_codes(&client.receive()), ["KL2002"]);
    insta::assert_snapshot!(text);
    client.finish();
}

/// `text` after the fix all action, and the codes the server then publishes. The new
/// text gets no fix all action.
fn fix_all(name: &str, text: &str) -> (String, Vec<String>) {
    let mut client = opened(name, text);
    let response = actions(&mut client, &everything(), Some(&["source.fixAll"]));
    let [action] = response["result"].as_array().expect("actions").as_slice() else {
        panic!("one action: {response}");
    };
    assert_eq!(action["title"], FIX_ALL);
    assert_eq!(action["kind"], "source.fixAll.kubelint");
    let uri = client.uri("pod.yaml").to_string();
    let edits = action["edit"]["changes"][&uri].as_array().expect("edits");
    assert_eq!(edits.len(), 1);
    let fixed = apply(text, edits);
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": fixed}],
        }),
    );
    let codes = published_codes(&client.receive());
    let again = actions(&mut client, &everything(), Some(&["source.fixAll"]));
    assert!(titles(&again).is_empty(), "{again}");
    client.finish();
    (fixed, codes)
}

#[test]
fn the_fix_all_action_applies_every_safe_fix() {
    let (fixed, codes) = fix_all("fix-all", ACTIONS);
    assert_eq!(codes, ["KL2002", "KL3003"]);
    insta::assert_snapshot!(fixed);
    let (crlf, _) = fix_all("fix-all-crlf", &ACTIONS.replace('\n', "\r\n"));
    assert_eq!(crlf, fixed.replace('\n', "\r\n"));
}

#[test]
fn offers_the_fix_all_action_to_the_kinds_that_hold_it_unless_automatic() {
    let mut client = opened("fix-all-kinds", ACTIONS);
    let cases: [(&[&str], bool); 7] = [
        (&["source"], true),
        (&["source.fixAll"], true),
        (&["source.fixAll.kubelint"], true),
        (&["refactor", "source"], true),
        (&["source.fix"], false),
        (&["source.organizeImports"], false),
        (&["source.fixAll.kubelint.more"], false),
    ];
    for (only, offered) in cases {
        let response = actions(&mut client, &everything(), Some(only));
        assert_eq!(titles(&response).contains(&FIX_ALL), offered, "{only:?}");
    }
    let uri = client.uri("pod.yaml");
    for (trigger, offered) in [(1, true), (2, false)] {
        let context = json!({"diagnostics": [], "triggerKind": trigger});
        let params =
            json!({"textDocument": {"uri": uri}, "range": everything(), "context": context});
        client.request("textDocument/codeAction", params);
        let response = client.receive();
        assert_eq!(titles(&response).contains(&FIX_ALL), offered, "{trigger}");
    }
    client.finish();
}

#[test]
fn writes_the_comment_with_the_file_line_ending() {
    let mut client = opened("crlf", &ACTIONS.replace('\n', "\r\n"));
    let value = json!({"start": {"line": 8, "character": 14}, "end": {"line": 8, "character": 14}});
    let response = actions(&mut client, &value, None);
    let uri = client.uri("pod.yaml").to_string();
    let edit = &response["result"][0]["edit"]["changes"][&uri][0];
    assert_eq!(
        edit["newText"],
        "      # kubelint-disable-next-line KL3003\r\n"
    );
    client.finish();
}

#[test]
fn offers_nothing_for_invalid_yaml() {
    let mut client = opened("invalid-yaml", "a: [\n");
    assert!(titles(&actions(&mut client, &everything(), None)).is_empty());
    client.finish();
}

#[test]
fn answers_unknown_documents_and_invalid_params() {
    let mut client = Client::start("unknown-document", &[("kubelint.toml", SELECT)], &[]);
    actions(&mut client, &everything(), None);
    client.request("textDocument/codeAction", json!({"range": everything()}));
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn offers_one_comment_per_rule_and_line() {
    let mut client = opened("per-line", ACTIONS);
    let line =
        json!({"start": {"line": 15, "character": 0}, "end": {"line": 15, "character": 300}});
    assert_eq!(
        titles(&actions(&mut client, &line, None)),
        [
            "Fix non-string-env-value (KL1009)",
            "Disable non-string-env-value (KL1009) for this line",
            "Fix non-string-env-value (KL1009)",
            FIX_ALL,
        ]
    );
    client.finish();
}

#[test]
fn offers_no_comment_where_it_would_not_silence_the_finding() {
    let mut client = opened("comments", COMMENTS);
    assert_eq!(
        titles(&actions(&mut client, &everything(), None)),
        ["Fix non-string-env-value (KL1009)", FIX_ALL]
    );
    client.finish();
}

#[test]
fn offers_no_comment_on_a_first_line_after_a_byte_order_mark() {
    let pod = "\u{feff}{apiVersion: v1, kind: Pod, metadata: {name: a}, \
               spec: {containers: [{name: a, image: \"nginx:latest\"}]}}\n";
    let mut client = opened("bom", pod);
    assert_eq!(
        titles(&actions(&mut client, &everything(), None)),
        ["Fix privilege-escalation-allowed (KL2002, unsafe)"]
    );
    client.finish();
}

#[test]
fn offers_nothing_for_other_languages_and_excluded_files() {
    let files = [("kubelint.toml", "[files]\nexclude = [\"pod.yaml\"]\n")];
    let mut client = Client::start("excluded", &files, &[]);
    client.open("pod.yaml", "yaml", ACTIONS);
    client.receive();
    assert!(titles(&actions(&mut client, &everything(), None)).is_empty());
    client.finish();
    let mut client = Client::start("markdown", &[("kubelint.toml", SELECT)], &[]);
    client.open("pod.yaml", "markdown", ACTIONS);
    assert!(titles(&actions(&mut client, &everything(), None)).is_empty());
    client.finish();
}
