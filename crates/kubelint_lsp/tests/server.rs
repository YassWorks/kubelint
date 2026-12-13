//! The language server over an in-memory connection, in a temporary workspace folder.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::thread::JoinHandle;
use std::time::Duration;

use kubelint_lsp::ServerError;
use lsp_server::{Connection, Message, Notification, Request, RequestId};
use lsp_types::Uri;
use serde_json::{Value, json};

const POD: &str = include_str!("fixtures/pod.yaml");
const CONFIG: &str = include_str!("fixtures/kubelint.toml");
const INVALID: &str = include_str!("fixtures/invalid.toml");

/// A client connected to a server whose workspace folders are in a temporary directory,
/// which is removed on drop.
struct Client {
    root: PathBuf,
    connection: Connection,
    server: Option<JoinHandle<Result<bool, ServerError>>>,
    transcript: String,
    requests: i32,
}

impl Client {
    /// Writes `files` into a new workspace folder and initializes a server, offering
    /// `encodings` as position encodings.
    fn start(name: &str, files: &[(&str, &str)], encodings: &[&str]) -> Self {
        Self::with_folders(name, files, encodings, &[""])
    }

    /// Like [`Self::start`], with `folders` below the temporary directory as the
    /// workspace folders.
    fn with_folders(
        name: &str,
        files: &[(&str, &str)],
        encodings: &[&str],
        folders: &[&str],
    ) -> Self {
        let root = std::env::temp_dir().join(format!("kubelint-lsp-{name}"));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).expect("mkdir");
        let (server, connection) = Connection::memory();
        let mut client = Self {
            root,
            connection,
            server: Some(std::thread::spawn(move || kubelint_lsp::run(&server))),
            transcript: String::new(),
            requests: 0,
        };
        for (file, text) in files {
            client.write(file, text);
        }
        let folders: Vec<Value> = (folders.iter())
            .map(|folder| json!({"uri": client.uri(folder), "name": folder}))
            .collect();
        client.request(
            "initialize",
            json!({
                "processId": null,
                "rootUri": null,
                "capabilities": {"general": {"positionEncodings": encodings}},
                "workspaceFolders": folders,
            }),
        );
        client.receive();
        client.notify("initialized", json!({}));
        client
    }

    fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().expect("has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    fn uri(&self, file: &str) -> Uri {
        Uri::from_file_path(self.root.join(file)).expect("absolute path")
    }

    fn open(&mut self, file: &str, language: &str, text: &str) {
        let uri = self.uri(file).to_string();
        self.open_uri(&uri, language, text);
    }

    fn open_uri(&mut self, uri: &str, language: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language, "version": 1, "text": text,
            }}),
        );
    }

    fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    fn request(&mut self, method: &str, params: Value) {
        self.requests += 1;
        let id = RequestId::from(self.requests);
        self.send(Request::new(id, method.to_owned(), params).into());
    }

    fn send(&mut self, message: Message) {
        self.record("client", &message);
        self.connection
            .sender
            .send(message)
            .expect("server is running");
    }

    fn receive(&mut self) {
        let message = (self.connection.receiver)
            .recv_timeout(Duration::from_secs(10))
            .expect("the server answers");
        self.record("server", &message);
    }

    fn record(&mut self, from: &str, message: &Message) {
        let text = serde_json::to_string_pretty(message).expect("serializable");
        let root = serde_json::to_string(&self.root.display().to_string()).expect("a string");
        let text = text
            .replace(self.uri("").as_str(), "file:///[ROOT]")
            .replace(env!("CARGO_PKG_VERSION"), "[VERSION]")
            .replace(root.trim_matches('"'), "[ROOT]")
            .replace("\\\\", "/");
        writeln!(self.transcript, "--- {from}\n{text}").expect("writes to a string");
    }

    /// Shuts the server down and returns everything sent and received.
    fn finish(mut self) -> String {
        self.request("shutdown", Value::Null);
        self.receive();
        assert!(self.exit(), "the server saw the shutdown");
        std::mem::take(&mut self.transcript)
    }

    /// Sends `exit` and returns whether the server saw a shutdown first.
    fn exit(&mut self) -> bool {
        self.notify("exit", Value::Null);
        let server = self.server.take().expect("started");
        server
            .join()
            .expect("no panic")
            .expect("no connection error")
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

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
