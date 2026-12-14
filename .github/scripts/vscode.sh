#!/usr/bin/env bash
set -euo pipefail

cargo build --locked --bin kubelint
export PATH="$PWD/target/debug:$PATH"
cd editors/vscode
npm ci
npm run compile
npm run package
rm -rf out/vsix
unzip -q kubelint.vsix -d out/vsix
oldest="$(node -p 'require("./package.json").engines.vscode.slice(1)')"
for version in "$oldest" stable; do
  EXTENSION_PATH="$PWD/out/vsix/extension" VSCODE_VERSION="$version" xvfb-run -a npm test
done
