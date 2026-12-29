import * as assert from "node:assert";
import * as vscode from "vscode";

function workspaceFile(name: string): vscode.Uri {
  const folder = vscode.workspace.workspaceFolders?.[0];
  assert.ok(folder, "the test workspace is open");
  return vscode.Uri.joinPath(folder.uri, name);
}

function codes(uri: vscode.Uri): string[] {
  return vscode.languages
    .getDiagnostics(uri)
    .map(({ code }) => String(typeof code === "object" ? code.value : code));
}

function sleep(milliseconds: number): Promise<void> {
  return new Promise((resolve) => setTimeout(resolve, milliseconds));
}

async function waitForCodes(uri: vscode.Uri, expected: string[]): Promise<void> {
  for (let attempt = 0; attempt < 200; attempt++) {
    if (JSON.stringify(codes(uri)) === JSON.stringify(expected)) {
      return;
    }
    await sleep(100);
  }
  assert.deepStrictEqual(codes(uri), expected);
}

// VS Code cancels a code action request when the document or its providers change, and
// then returns no actions or throws "Canceled".
async function waitForActions(
  uri: vscode.Uri,
  range: vscode.Range,
  kind?: string,
): Promise<vscode.CodeAction[]> {
  let actions: vscode.CodeAction[] = [];
  for (let attempt = 0; attempt < 100 && actions.length === 0; attempt++) {
    try {
      actions = await vscode.commands.executeCommand<vscode.CodeAction[]>(
        "vscode.executeCodeActionProvider",
        uri,
        range,
        kind,
      );
    } catch (error) {
      if (!(error instanceof Error && error.message === "Canceled")) {
        throw error;
      }
    }
    if (actions.length === 0) {
      await sleep(100);
    }
  }
  return actions;
}

describe("kubelint server", () => {
  it("reports the rules kubelint.toml selects and applies a quick fix", async () => {
    const uri = workspaceFile("pod.yaml");
    const document = await vscode.workspace.openTextDocument(uri);
    await vscode.window.showTextDocument(document);
    await waitForCodes(uri, ["KL1009"]);

    const [diagnostic] = vscode.languages.getDiagnostics(uri);
    assert.strictEqual(diagnostic.source, "kubelint");
    assert.strictEqual(diagnostic.range.start.line, 10);

    const actions = await waitForActions(uri, diagnostic.range);
    const fix = actions.find((action) => action.isPreferred);
    assert.ok(fix?.edit, `a preferred fix among ${actions.map((a) => a.title)}`);
    assert.ok(await vscode.workspace.applyEdit(fix.edit));

    assert.strictEqual(document.lineAt(10).text, '          value: "8080"');
    await waitForCodes(uri, []);
    await vscode.commands.executeCommand("workbench.action.files.revert");
  });

  it("applies every safe fix with source.fixAll.kubelint", async () => {
    const uri = workspaceFile("pod.yaml");
    const document = await vscode.workspace.openTextDocument(uri);
    await vscode.window.showTextDocument(document);
    await waitForCodes(uri, ["KL1009"]);

    const actions = await waitForActions(
      uri,
      new vscode.Range(0, 0, 0, 0),
      vscode.CodeActionKind.SourceFixAll.value,
    );
    assert.deepStrictEqual(
      actions.map((action) => action.kind?.value),
      ["source.fixAll.kubelint"],
    );
    const [fixAll] = actions;
    assert.ok(fixAll.edit);
    assert.ok(await vscode.workspace.applyEdit(fixAll.edit));

    assert.strictEqual(document.lineAt(10).text, '          value: "8080"');
    await waitForCodes(uri, []);
    await vscode.commands.executeCommand("workbench.action.files.revert");
  });

  it("restarts the server with the executable kubelint.path names", async () => {
    const uri = workspaceFile("pod.yaml");
    await vscode.window.showTextDocument(uri);
    await waitForCodes(uri, ["KL1009"]);

    const settings = vscode.workspace.getConfiguration("kubelint");
    try {
      await settings.update("path", "kubelint-missing", vscode.ConfigurationTarget.Global);
      await waitForCodes(uri, []);
      const executable = process.env.KUBELINT_PATH;
      assert.ok(executable, "KUBELINT_PATH names the kubelint executable");
      await settings.update("path", executable, vscode.ConfigurationTarget.Global);
      await waitForCodes(uri, ["KL1009"]);
      await settings.update("path", "kubelint-missing", vscode.ConfigurationTarget.Global);
      await waitForCodes(uri, []);
    } finally {
      await settings.update("path", undefined, vscode.ConfigurationTarget.Global);
    }
    await waitForCodes(uri, ["KL1009"]);
  });

  it("reads kubelint.toml again when it changes on disk", async () => {
    const uri = workspaceFile("pod.yaml");
    await vscode.window.showTextDocument(uri);
    await waitForCodes(uri, ["KL1009"]);

    const config = workspaceFile("kubelint.toml");
    const original = await vscode.workspace.fs.readFile(config);
    try {
      const wider = '[lint]\nselect = ["KL1009", "KL3003"]\n';
      await vscode.workspace.fs.writeFile(config, Buffer.from(wider));
      await waitForCodes(uri, ["KL3003", "KL1009"]);
    } finally {
      await vscode.workspace.fs.writeFile(config, original);
    }
    await waitForCodes(uri, ["KL1009"]);
  });

  it("lints untitled YAML but not other languages", async () => {
    const content = (await vscode.workspace.fs.readFile(workspaceFile("pod.yaml"))).toString();
    const plaintext = await vscode.workspace.openTextDocument({ language: "plaintext", content });
    const yaml = await vscode.workspace.openTextDocument({ language: "yaml", content });
    await waitForCodes(yaml.uri, ["KL1009"]);
    assert.deepStrictEqual(codes(plaintext.uri), []);
  });
});
