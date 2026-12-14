#!/usr/bin/env bash
set -euo pipefail

cargo build --locked --bin kubelint
export PATH="$PWD/target/debug:$PATH" KUBELINT_PATH="$PWD/target/debug/kubelint"
cd editors/vscode
npm ci
npm run compile
npm run package
unpacked="$(mktemp -d)"
trap 'rm -rf "$unpacked"' EXIT
unzip -q kubelint.vsix -d "$unpacked"
oldest="$(node -p 'require("./package.json").engines.vscode.slice(1)')"
for version in "$oldest" stable; do
  EXTENSION_PATH="$unpacked/extension" VSCODE_VERSION="$version" xvfb-run -a npm test
done
