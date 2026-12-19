//! Publishing diagnostics.

use crate::client::{Client, published_codes};
use serde_json::{Value, json};

const POD: &str = include_str!("../fixtures/pod.yaml");
const CONFIG: &str = include_str!("../fixtures/kubelint.toml");
const INVALID: &str = include_str!("../fixtures/invalid.toml");

#[test]
fn publishes_diagnostics_with_utf16_positions() {
    let mut client = Client::start("utf16", &[("kubelint.toml", "")], &["utf-16"]);
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn picks_utf8_positions_when_offered() {
    let mut client = Client::start("utf8", &[("kubelint.toml", "")], &["utf-8", "utf-16"]);
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn lints_again_on_change_and_clears_on_close() {
    let mut client = Client::start("change", &[("kubelint.toml", CONFIG)], &[]);
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    let uri = client.uri("pod.yaml");
    let fixed = POD.replace("nginx:latest", "nginx:1.29");
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"text": fixed}],
        }),
    );
    client.receive();
    client.notify(
        "textDocument/didClose",
        json!({"textDocument": {"uri": uri}}),
    );
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn skips_excluded_files_and_other_languages() {
    let mut client = Client::start("exclude", &[("kubelint.toml", CONFIG)], &[]);
    client.open("generated/pod.yaml", "yaml", POD);
    client.receive();
    client.open("notes.md", "markdown", POD);
    insta::assert_snapshot!(client.finish());
}

#[test]
fn reports_an_invalid_configuration_once() {
    let mut client = Client::start("invalid", &[("kubelint.toml", INVALID)], &[]);
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    client.receive();
    client.open("other.yaml", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn reads_the_configuration_again_when_it_is_saved() {
    let mut client = Client::start("reload", &[("kubelint.toml", INVALID)], &[]);
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    client.receive();
    client.write("kubelint.toml", CONFIG);
    let uri = client.uri("kubelint.toml");
    client.notify(
        "textDocument/didSave",
        json!({"textDocument": {"uri": uri}}),
    );
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn reads_the_configuration_again_when_a_watched_file_changes() {
    let mut client = Client::watching("watched", &[("kubelint.toml", INVALID)]);
    client.receive();
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    client.receive();
    client.write("kubelint.toml", CONFIG);
    for file in ["pod.yaml", "kubelint.toml"] {
        let uri = client.uri(file);
        client.notify(
            "workspace/didChangeWatchedFiles",
            json!({"changes": [{"uri": uri, "type": 2}]}),
        );
    }
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn answers_an_unknown_request_with_an_error() {
    let mut client = Client::start("unknown", &[("kubelint.toml", "")], &[]);
    client.request("textDocument/hover", json!({}));
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn keeps_crlf_positions_on_their_lines() {
    let mut client = Client::start("crlf", &[("kubelint.toml", "")], &["utf-16"]);
    client.open("pod.yaml", "yaml", &POD.replace('\n', "\r\n"));
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn clients_with_one_name_keep_their_own_folders() {
    let first = Client::start("same", &[("kubelint.toml", CONFIG)], &[]);
    let mut second = Client::start("same", &[("kubelint.toml", CONFIG)], &[]);
    drop(first);
    second.open("pod.yaml", "yaml", POD);
    assert_eq!(published_codes(&second.receive()), ["KL3003"]);
}

#[test]
fn uses_the_settings_of_the_innermost_folder_or_the_document_directory() {
    let files = [
        ("a/kubelint.toml", ""),
        ("a/inner/kubelint.toml", CONFIG),
        ("a/inner/sub/kubelint.toml", ""),
        ("outside/kubelint.toml", CONFIG),
    ];
    let mut client = Client::with_folders("folders", &files, &[], &["a", "a/inner"]);
    client.open("a/inner/sub/pod.yaml", "yaml", POD);
    client.receive();
    client.open("outside/pod.yaml", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn lints_a_document_that_is_not_a_file_with_the_first_folder_settings() {
    let mut client = Client::start("untitled", &[("kubelint.toml", CONFIG)], &[]);
    client.open_uri("untitled:Untitled-1", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn reports_a_configuration_shared_by_two_folders_once() {
    let files = [("kubelint.toml", INVALID)];
    let mut client = Client::with_folders("shared", &files, &[], &["a", "b"]);
    client.open("a/pod.yaml", "yaml", POD);
    client.receive();
    client.receive();
    client.open("b/pod.yaml", "yaml", POD);
    client.receive();
    insta::assert_snapshot!(client.finish());
}

#[test]
fn drops_notifications_it_cannot_read_and_partial_changes() {
    let mut client = Client::start("params", &[("kubelint.toml", CONFIG)], &[]);
    let uri = client.uri("pod.yaml");
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": uri, "version": 1, "text": POD}}),
    );
    client.notify(
        "textDocument/didOpen",
        json!({"textDocument": {"uri": "not a uri"}}),
    );
    client.open("pod.yaml", "yaml", POD);
    client.receive();
    let range = json!({"start": {"line": 0, "character": 0}, "end": {"line": 0, "character": 0}});
    client.notify(
        "textDocument/didChange",
        json!({
            "textDocument": {"uri": uri, "version": 2},
            "contentChanges": [{"range": range, "text": "x"}],
        }),
    );
    insta::assert_snapshot!(client.finish());
}

#[test]
fn rejects_requests_after_shutdown_and_ignores_notifications() {
    let mut client = Client::start("shutdown", &[("kubelint.toml", "")], &[]);
    client.request("shutdown", Value::Null);
    client.receive();
    client.open("pod.yaml", "yaml", POD);
    client.request("textDocument/hover", json!({}));
    client.receive();
    assert!(client.exit());
    insta::assert_snapshot!(std::mem::take(&mut client.transcript));
}

#[test]
fn reports_an_exit_without_shutdown() {
    let mut client = Client::start("exit", &[("kubelint.toml", "")], &[]);
    assert!(!client.exit());
}
