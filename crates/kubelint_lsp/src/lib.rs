//! The language server behind `kubelint server`: it lints the YAML documents an editor
//! opens and publishes their diagnostics (`docs/architecture.md#language-server`).

mod convert;
mod workspace;

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use kubelint_source::SourceFile;
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, Response};
use lsp_types::{
    DidChangeTextDocumentNotification, DidChangeTextDocumentParams,
    DidCloseTextDocumentNotification, DidCloseTextDocumentParams, DidOpenTextDocumentNotification,
    DidOpenTextDocumentParams, DidSaveTextDocumentNotification, DidSaveTextDocumentParams,
    InitializeParams, InitializeResult, LanguageKind, MessageType, Notification as _,
    PublishDiagnosticsNotification, PublishDiagnosticsParams, Save, ServerCapabilities, ServerInfo,
    ShowMessageNotification, ShowMessageParams, TextDocumentContentChangeEvent,
    TextDocumentSyncKind, TextDocumentSyncOptions, Uri, WorkspaceFolders,
};

use crate::convert::Encoding;
use crate::workspace::{Lookup, Workspace};

/// A failure of the connection itself: the client broke the protocol or went away.
#[derive(Debug)]
pub struct ServerError(String);

impl fmt::Display for ServerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ServerError {}

fn error(err: impl fmt::Display) -> ServerError {
    ServerError(err.to_string())
}

/// Serves `connection` until the client asks the server to shut down.
pub fn run(connection: &Connection) -> Result<(), ServerError> {
    let (id, params) = connection.initialize_start().map_err(error)?;
    let params: InitializeParams = serde_json::from_value(params).map_err(error)?;
    let encoding = Encoding::negotiate(&params.capabilities);
    let result = InitializeResult {
        capabilities: ServerCapabilities {
            position_encoding: Some(encoding.kind()),
            text_document_sync: Some(
                TextDocumentSyncOptions {
                    open_close: Some(true),
                    change: Some(TextDocumentSyncKind::Full),
                    save: Some(Save::Bool(true)),
                    ..TextDocumentSyncOptions::default()
                }
                .into(),
            ),
            ..ServerCapabilities::default()
        },
        server_info: Some(ServerInfo {
            name: "kubelint".to_owned(),
            version: Some(env!("CARGO_PKG_VERSION").to_owned()),
        }),
    };
    let result = serde_json::to_value(result).map_err(error)?;
    connection.initialize_finish(id, result).map_err(error)?;
    let folders = match params.workspace_folders_initialize_params.workspace_folders {
        Some(WorkspaceFolders::WorkspaceFolderList(folders)) => folders
            .iter()
            .filter_map(|folder| folder.uri.to_file_path().ok())
            .collect(),
        Some(WorkspaceFolders::Null) | None => Vec::new(),
    };
    let mut server = Server {
        connection,
        encoding,
        documents: HashMap::new(),
        workspace: Workspace::new(folders),
    };
    for message in &connection.receiver {
        match message {
            Message::Request(request) => {
                if connection.handle_shutdown(&request).map_err(error)? {
                    return Ok(());
                }
                server.request(request)?;
            }
            Message::Notification(notification) => server.notification(notification)?,
            Message::Response(_) => {}
        }
    }
    Ok(())
}

struct Document {
    text: String,
    version: i32,
    is_yaml: bool,
}

struct Server<'a> {
    connection: &'a Connection,
    encoding: Encoding,
    documents: HashMap<Uri, Document>,
    workspace: Workspace,
}

impl Server<'_> {
    fn request(&self, request: Request) -> Result<(), ServerError> {
        let message = format!("kubelint does not handle `{}`", request.method);
        self.send(Response::new_err(
            request.id,
            ErrorCode::MethodNotFound as i32,
            message,
        ))
    }

    fn notification(&mut self, notification: Notification) -> Result<(), ServerError> {
        let method = notification.method.as_str();
        if method == DidOpenTextDocumentNotification::METHOD.as_str() {
            let params: DidOpenTextDocumentParams = extract(notification)?;
            let document = params.text_document;
            self.documents.insert(
                document.uri.clone(),
                Document {
                    text: document.text,
                    version: document.version,
                    is_yaml: document.language_id == LanguageKind::YAML,
                },
            );
            self.lint(&document.uri)
        } else if method == DidChangeTextDocumentNotification::METHOD.as_str() {
            let params: DidChangeTextDocumentParams = extract(notification)?;
            let uri = params.text_document.text_document_identifier.uri;
            let whole = params
                .content_changes
                .into_iter()
                .rev()
                .find_map(|change| match change {
                    TextDocumentContentChangeEvent::TextDocumentContentChangeWholeDocument(
                        whole,
                    ) => Some(whole.text),
                    TextDocumentContentChangeEvent::TextDocumentContentChangePartial(_) => None,
                });
            if let (Some(document), Some(text)) = (self.documents.get_mut(&uri), whole) {
                document.text = text;
                document.version = params.text_document.version;
            }
            self.lint(&uri)
        } else if method == DidSaveTextDocumentNotification::METHOD.as_str() {
            let params: DidSaveTextDocumentParams = extract(notification)?;
            let uri = params.text_document.uri;
            if uri
                .to_file_path()
                .is_ok_and(|path| workspace::is_config(&path))
            {
                self.workspace.reload();
                let uris: Vec<Uri> = self.documents.keys().cloned().collect();
                return uris.iter().try_for_each(|uri| self.lint(uri));
            }
            self.lint(&uri)
        } else if method == DidCloseTextDocumentNotification::METHOD.as_str() {
            let params: DidCloseTextDocumentParams = extract(notification)?;
            let uri = params.text_document.uri;
            self.documents.remove(&uri);
            self.publish(uri, None, Vec::new())
        } else {
            Ok(())
        }
    }

    /// Lints an open document and publishes its diagnostics.
    fn lint(&mut self, uri: &Uri) -> Result<(), ServerError> {
        let Some(document) = self.documents.get(uri) else {
            return Ok(());
        };
        if !document.is_yaml {
            return Ok(());
        }
        let path = uri.to_file_path().ok();
        let (linter, problem) = match self.workspace.linter(path.as_deref()) {
            Lookup::Lint(linter) => (Some(linter), None),
            Lookup::Excluded => (None, None),
            Lookup::Invalid { message, new } => (None, new.then_some(message)),
        };
        let diagnostics = linter.map_or_else(Vec::new, |linter| {
            let file = SourceFile::new(
                path.unwrap_or_else(|| PathBuf::from(uri.as_str())),
                document.text.as_str(),
            );
            let result = linter.lint(std::slice::from_ref(&file));
            result
                .diagnostics
                .iter()
                .map(|diagnostic| convert::diagnostic(&file, uri, diagnostic, self.encoding))
                .collect()
        });
        let version = Some(document.version);
        if let Some(message) = problem {
            self.notify::<ShowMessageNotification>(ShowMessageParams {
                kind: MessageType::Error,
                message,
            })?;
        }
        self.publish(uri.clone(), version, diagnostics)
    }

    fn publish(
        &self,
        uri: Uri,
        version: Option<i32>,
        diagnostics: Vec<lsp_types::Diagnostic>,
    ) -> Result<(), ServerError> {
        self.notify::<PublishDiagnosticsNotification>(PublishDiagnosticsParams {
            uri,
            version,
            diagnostics,
        })
    }

    fn notify<N: lsp_types::Notification>(&self, params: N::Params) -> Result<(), ServerError>
    where
        N::Params: serde::Serialize,
    {
        self.send(Notification::new(N::METHOD.as_str().to_owned(), params))
    }

    fn send(&self, message: impl Into<Message>) -> Result<(), ServerError> {
        self.connection.sender.send(message.into()).map_err(error)
    }
}

fn extract<P: serde::de::DeserializeOwned>(notification: Notification) -> Result<P, ServerError> {
    serde_json::from_value(notification.params).map_err(error)
}
