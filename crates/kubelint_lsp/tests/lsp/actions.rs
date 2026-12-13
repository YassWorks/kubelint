//! Code actions: each finding's fix and a suppression comment, as quick fixes.

use serde_json::{Value, json};

use crate::client::Client;

const ACTIONS: &str = include_str!("../fixtures/actions.yaml");
const SELECT: &str = include_str!("../fixtures/actions.toml");

/// The whole fixture, which ends on line 12.
fn everything() -> Value {
    json!({"start": {"line": 0, "character": 0}, "end": {"line": 12, "character": 0}})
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

/// `text` with `edits` applied. Positions count bytes, which equals UTF-16 for ASCII.
fn apply(text: &str, edits: &[Value]) -> String {
    let offset = |position: &Value| {
        let line = usize::try_from(position["line"].as_u64().expect("a line")).expect("small");
        let column = position["character"].as_u64().expect("a character");
        let start: usize = text.split_inclusive('\n').take(line).map(str::len).sum();
        start + usize::try_from(column).expect("small")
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
        ]
    );
    let blank = json!({"start": {"line": 1, "character": 0}, "end": {"line": 1, "character": 3}});
    assert!(titles(&actions(&mut client, &blank, None)).is_empty());
    client.finish();
}

#[test]
fn offers_nothing_when_quick_fixes_are_not_wanted() {
    let mut client = opened("only", ACTIONS);
    let refactor = actions(&mut client, &everything(), Some(&["refactor"]));
    assert!(titles(&refactor).is_empty());
    let quick_fixes = actions(&mut client, &everything(), Some(&["quickfix"]));
    assert_eq!(titles(&quick_fixes).len(), 5);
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
    let published = client.receive();
    let codes: Vec<&str> = (published["params"]["diagnostics"]
        .as_array()
        .expect("a list"))
    .iter()
    .map(|diagnostic| diagnostic["code"].as_str().expect("a code"))
    .collect();
    assert_eq!(codes, ["KL2002"]);
    insta::assert_snapshot!(text);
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
