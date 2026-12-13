//! The language server behind `kubelint server`: it lints the YAML documents an editor
//! opens and publishes their diagnostics (`docs/architecture.md#language-server`).

mod actions;
mod convert;
mod workspace;

use std::collections::HashMap;
use std::fmt;
use std::path::PathBuf;

use kubelint_diagnostics::Diagnostic;
use kubelint_source::SourceFile;
use lsp_server::{Connection, ErrorCode, Message, Notification, Request, RequestId, Response};
use lsp_types::{
    CodeActionParams, CodeActionRequest, DidChangeTextDocumentNotification,
    DidChangeTextDocumentParams, DidCloseTextDocumentNotification, DidCloseTextDocumentParams,
    DidOpenTextDocumentNotification, DidOpenTextDocumentParams, DidSaveTextDocumentNotification,
    DidSaveTextDocumentParams, ExitNotification, InitializeParams, InitializeResult, LanguageKind,
    MessageType, Notification as _, PublishDiagnosticsNotification, PublishDiagnosticsParams,
    Request as _, Save, ServerCapabilities, ServerInfo, ShowMessageNotification, ShowMessageParams,
    ShutdownRequest, TextDocumentContentChangeEvent, TextDocumentSyncKind, TextDocumentSyncOptions,
    Uri, WorkspaceFolders,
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

/// Serves standard input and output. Returns whether the client asked for a shutdown
/// before the connection ended, which the protocol turns into exit code 0, else 1.
pub fn serve_stdio() -> Result<bool, ServerError> {
    let (connection, io_threads) = Connection::stdio();
    let shut_down = run(&connection)?;
    drop(connection);
    io_threads.join().map_err(error)?;
    Ok(shut_down)
}

/// Serves `connection` until the client sends `exit` or the connection ends. Returns
/// whether a `shutdown` request came first.
pub fn run(connection: &Connection) -> Result<bool, ServerError> {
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
            code_action_provider: Some(true.into()),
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
        client: Client(connection),
        encoding,
        documents: HashMap::new(),
        workspace: Workspace::new(folders),
    };
    let mut shut_down = false;
    for message in &connection.receiver {
        match message {
            Message::Request(request) if shut_down => server.client.reject(
                request.id,
                ErrorCode::InvalidRequest,
                format!("`{}` after shutdown", request.method),
            )?,
            Message::Request(request) if request.method == ShutdownRequest::METHOD.as_str() => {
                shut_down = true;
                server.client.send(Response::new_ok(request.id, ()))?;
            }
            Message::Request(request) if request.method == CodeActionRequest::METHOD.as_str() => {
                server.code_action(request)?;
            }
            Message::Request(request) => server.client.reject(
                request.id,
                ErrorCode::MethodNotFound,
                format!("kubelint does not handle `{}`", request.method),
            )?,
            Message::Notification(notification)
                if notification.method == ExitNotification::METHOD.as_str() =>
            {
                return Ok(shut_down);
            }
            Message::Notification(_) if shut_down => {}
            Message::Notification(notification) => server.notification(notification)?,
            Message::Response(_) => {}
        }
    }
    Ok(shut_down)
}

struct Document {
    file: SourceFile,
    version: i32,
    is_yaml: bool,
    /// The findings of the last lint, which code actions offer to fix.
    diagnostics: Vec<Diagnostic>,
}

struct Server<'a> {
    client: Client<'a>,
    encoding: Encoding,
    documents: HashMap<Uri, Document>,
    workspace: Workspace,
}

impl Server<'_> {
    fn code_action(&self, Request { id, method, params }: Request) -> Result<(), ServerError> {
        let params: CodeActionParams = match serde_json::from_value(params) {
            Ok(params) => params,
            Err(err) => {
                let message = format!("invalid `{method}` params: {err}");
                return self.client.reject(id, ErrorCode::InvalidParams, message);
            }
        };
        let actions = match self.documents.get(&params.text_document.uri) {
            Some(document) => actions::code_actions(
                &params,
                &document.file,
                &document.diagnostics,
                self.encoding,
            ),
            None => Vec::new(),
        };
        self.client.send(Response::new_ok(id, actions))
    }

    /// Handles a notification. Params that do not parse are logged and dropped, since a
    /// notification gets no reply.
    fn notification(&mut self, notification: Notification) -> Result<(), ServerError> {
        let method = notification.method.clone();
        if let Err(err) = self.dispatch(notification) {
            match err {
                Handled::Connection(err) => return Err(err),
                Handled::Params(err) => eprintln!("kubelint: invalid `{method}` params: {err}"),
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, notification: Notification) -> Result<(), Handled> {
        let method = notification.method.as_str();
        if method == DidOpenTextDocumentNotification::METHOD.as_str() {
            let params: DidOpenTextDocumentParams = extract(notification)?;
            let document = params.text_document;
            let opened = Document {
                file: source_file(&document.uri, document.text),
                version: document.version,
                is_yaml: document.language_id == LanguageKind::YAML,
                diagnostics: Vec::new(),
            };
            let opened = self.documents.entry(document.uri).insert_entry(opened);
            let found = lint(
                &self.client,
                &mut self.workspace,
                self.encoding,
                opened.key(),
                opened.get(),
            )?;
            opened.into_mut().diagnostics = found;
            Ok(())
        } else if method == DidChangeTextDocumentNotification::METHOD.as_str() {
            let params: DidChangeTextDocumentParams = extract(notification)?;
            let identifier = params.text_document;
            let uri = identifier.text_document_identifier.uri;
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
            let Some(text) = whole else {
                eprintln!("kubelint: a change to {uri} is not the whole document, ignored");
                return Ok(());
            };
            let Some(document) = self.documents.get_mut(&uri) else {
                return Ok(());
            };
            document.file = source_file(&uri, text);
            document.version = identifier.version;
            document.diagnostics = lint(
                &self.client,
                &mut self.workspace,
                self.encoding,
                &uri,
                document,
            )?;
            Ok(())
        } else if method == DidSaveTextDocumentNotification::METHOD.as_str() {
            let params: DidSaveTextDocumentParams = extract(notification)?;
            let uri = params.text_document.uri;
            if uri
                .to_file_path()
                .is_ok_and(|path| workspace::is_config(&path))
            {
                self.workspace.reload();
                return self.documents.iter_mut().try_for_each(|(uri, document)| {
                    document.diagnostics = lint(
                        &self.client,
                        &mut self.workspace,
                        self.encoding,
                        uri,
                        document,
                    )?;
                    Ok(())
                });
            }
            if let Some(document) = self.documents.get_mut(&uri) {
                document.diagnostics = lint(
                    &self.client,
                    &mut self.workspace,
                    self.encoding,
                    &uri,
                    document,
                )?;
            }
            Ok(())
        } else if method == DidCloseTextDocumentNotification::METHOD.as_str() {
            let params: DidCloseTextDocumentParams = extract(notification)?;
            let uri = params.text_document.uri;
            self.documents.remove(&uri);
            Ok(self.client.publish(uri, None, Vec::new())?)
        } else {
            Ok(())
        }
    }
}

/// Lints an open document, publishes its diagnostics and returns them.
fn lint(
    client: &Client,
    workspace: &mut Workspace,
    encoding: Encoding,
    uri: &Uri,
    document: &Document,
) -> Result<Vec<Diagnostic>, Handled> {
    if !document.is_yaml {
        return Ok(Vec::new());
    }
    let path = uri.to_file_path().ok();
    let found = match workspace.linter(path.as_deref()) {
        Lookup::Lint(linter) => {
            linter
                .lint(std::slice::from_ref(&document.file))
                .diagnostics
        }
        Lookup::Excluded => Vec::new(),
        Lookup::Invalid { message, new } => {
            if new {
                client.notify::<ShowMessageNotification>(ShowMessageParams {
                    kind: MessageType::Error,
                    message,
                })?;
            }
            Vec::new()
        }
    };
    let shown = (found.iter())
        .map(|diagnostic| convert::diagnostic(&document.file, uri, diagnostic, encoding))
        .collect();
    client.publish(uri.clone(), Some(document.version), shown)?;
    Ok(found)
}

/// Why a notification was not handled.
enum Handled {
    Params(serde_json::Error),
    Connection(ServerError),
}

impl From<ServerError> for Handled {
    fn from(err: ServerError) -> Self {
        Self::Connection(err)
    }
}

/// The connection's sending half.
struct Client<'a>(&'a Connection);

impl Client<'_> {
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

    fn reject(&self, id: RequestId, code: ErrorCode, message: String) -> Result<(), ServerError> {
        self.send(Response::new_err(id, code as i32, message))
    }

    fn send(&self, message: impl Into<Message>) -> Result<(), ServerError> {
        self.0.sender.send(message.into()).map_err(error)
    }
}

/// A document's text, named by its path, or by its URI when it is not a file.
fn source_file(uri: &Uri, text: String) -> SourceFile {
    let path = uri
        .to_file_path()
        .unwrap_or_else(|()| PathBuf::from(uri.as_str()));
    SourceFile::new(path, text)
}

fn extract<P: serde::de::DeserializeOwned>(notification: Notification) -> Result<P, Handled> {
    serde_json::from_value(notification.params).map_err(Handled::Params)
}
