//! A test client of the language server over an in-memory connection.

use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::JoinHandle;
use std::time::Duration;

use kubelint_lsp::ServerError;
use lsp_server::{Connection, Message, Notification, Request, RequestId};
use lsp_types::Uri;
use serde_json::{Value, json};

/// A client connected to a server whose workspace folders are in a temporary directory,
/// which is removed on drop.
pub(crate) struct Client {
    root: PathBuf,
    connection: Connection,
    server: Option<JoinHandle<Result<bool, ServerError>>>,
    pub(crate) transcript: String,
    requests: i32,
}

impl Client {
    /// Writes `files` into a new workspace folder and initializes a server, offering
    /// `encodings` as position encodings.
    pub(crate) fn start(name: &str, files: &[(&str, &str)], encodings: &[&str]) -> Self {
        Self::with_folders(name, files, encodings, &[""])
    }

    /// Like [`Self::start`], with `folders` below the temporary directory as the
    /// workspace folders.
    pub(crate) fn with_folders(
        name: &str,
        files: &[(&str, &str)],
        encodings: &[&str],
        folders: &[&str],
    ) -> Self {
        Self::init(name, files, encodings, folders, None)
    }

    /// Like [`Self::start`], for a client that lets the server register file watchers.
    pub(crate) fn watching(name: &str, files: &[(&str, &str)]) -> Self {
        let workspace = json!({"didChangeWatchedFiles": {"dynamicRegistration": true}});
        Self::init(name, files, &[], &[""], Some(workspace))
    }

    fn init(
        name: &str,
        files: &[(&str, &str)],
        encodings: &[&str],
        folders: &[&str],
        workspace: Option<Value>,
    ) -> Self {
        static CLIENTS: AtomicUsize = AtomicUsize::new(0);
        let id = CLIENTS.fetch_add(1, Ordering::Relaxed);
        let root =
            std::env::temp_dir().join(format!("kubelint-lsp-{}-{id}-{name}", std::process::id()));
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
        let mut capabilities = json!({
            "general": {"positionEncodings": encodings},
            "textDocument": {"codeAction": {"codeActionLiteralSupport": {
                "codeActionKind": {"valueSet": ["quickfix"]},
            }}},
        });
        if let Some(workspace) = workspace {
            capabilities["workspace"] = workspace;
        }
        client.request(
            "initialize",
            json!({
                "processId": null,
                "rootUri": null,
                "capabilities": capabilities,
                "workspaceFolders": folders,
            }),
        );
        client.receive();
        client.notify("initialized", json!({}));
        client
    }

    pub(crate) fn write(&self, file: &str, text: &str) {
        let path = self.root.join(file);
        std::fs::create_dir_all(path.parent().expect("has a parent")).expect("mkdir");
        std::fs::write(path, text).expect("write");
    }

    pub(crate) fn uri(&self, file: &str) -> Uri {
        Uri::from_file_path(self.root.join(file)).expect("absolute path")
    }

    pub(crate) fn open(&mut self, file: &str, language: &str, text: &str) {
        let uri = self.uri(file).to_string();
        self.open_uri(&uri, language, text);
    }

    pub(crate) fn open_uri(&mut self, uri: &str, language: &str, text: &str) {
        self.notify(
            "textDocument/didOpen",
            json!({"textDocument": {
                "uri": uri, "languageId": language, "version": 1, "text": text,
            }}),
        );
    }

    pub(crate) fn notify(&mut self, method: &str, params: Value) {
        self.send(Notification::new(method.to_owned(), params).into());
    }

    pub(crate) fn request(&mut self, method: &str, params: Value) {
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

    /// Receives the next message and returns it as JSON.
    pub(crate) fn receive(&mut self) -> Value {
        let message = (self.connection.receiver)
            .recv_timeout(Duration::from_secs(10))
            .expect("the server answers");
        self.record("server", &message);
        serde_json::to_value(message).expect("serializable")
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
    pub(crate) fn finish(mut self) -> String {
        self.request("shutdown", Value::Null);
        self.receive();
        assert!(self.exit(), "the server saw the shutdown");
        std::mem::take(&mut self.transcript)
    }

    /// Sends `exit` and returns whether the server saw a shutdown first.
    pub(crate) fn exit(&mut self) -> bool {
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

/// The rule codes of a `textDocument/publishDiagnostics` notification.
pub(crate) fn published_codes(published: &Value) -> Vec<String> {
    (published["params"]["diagnostics"]
        .as_array()
        .expect("a list")
        .iter())
    .map(|diagnostic| diagnostic["code"].as_str().expect("a code").to_owned())
    .collect()
}
