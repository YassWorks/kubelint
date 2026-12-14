import * as path from "node:path";
import { runTests } from "@vscode/test-electron";

const root = path.resolve(__dirname, "../../..");

runTests({
  version: process.env.VSCODE_VERSION,
  extensionDevelopmentPath: process.env.EXTENSION_PATH ?? root,
  extensionTestsPath: path.join(__dirname, "suite"),
  launchArgs: [path.join(root, "test-workspace"), "--disable-extensions"],
}).catch((error: unknown) => {
  console.error(error);
  process.exit(1);
});
