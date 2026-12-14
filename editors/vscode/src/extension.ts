import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

let client: LanguageClient | undefined;
let outputChannel: vscode.LogOutputChannel;
let restart = Promise.resolve();

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  outputChannel = vscode.window.createOutputChannel("kubelint", { log: true });
  context.subscriptions.push(
    outputChannel,
    vscode.workspace.onDidChangeConfiguration((event) => {
      if (event.affectsConfiguration("kubelint.path")) {
        restart = restart.then(stop).then(start);
      }
    }),
  );
  await start();
}

export async function deactivate(): Promise<void> {
  await stop();
}

async function start(): Promise<void> {
  const command =
    vscode.workspace.getConfiguration("kubelint").get<string>("path") || "kubelint";
  client = new LanguageClient(
    "kubelint",
    "kubelint",
    { command, args: ["server"] },
    {
      documentSelector: [
        { scheme: "file", language: "yaml" },
        { scheme: "untitled", language: "yaml" },
      ],
      outputChannel,
    },
  );
  try {
    await client.start();
  } catch (error) {
    client = undefined;
    void vscode.window.showErrorMessage(
      `kubelint: could not start \`${command} server\`: ${String(error)}. ` +
        "Install kubelint, or set `kubelint.path` to its executable.",
    );
  }
}

async function stop(): Promise<void> {
  await client?.stop().catch((error: unknown) => outputChannel.error(String(error)));
  client = undefined;
}
