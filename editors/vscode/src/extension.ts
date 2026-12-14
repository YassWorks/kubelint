import * as vscode from "vscode";
import { LanguageClient } from "vscode-languageclient/node";

let client: LanguageClient | undefined;

export async function activate(context: vscode.ExtensionContext): Promise<void> {
  context.subscriptions.push(
    vscode.workspace.onDidChangeConfiguration(async (event) => {
      if (event.affectsConfiguration("kubelint.path")) {
        await stop();
        await start();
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
    { documentSelector: [{ language: "yaml" }] },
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
  await client?.stop();
  client = undefined;
}
