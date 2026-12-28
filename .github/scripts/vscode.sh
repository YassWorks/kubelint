#!/usr/bin/env bash
set -euo pipefail

cargo build --locked --bin kubelint
export KUBELINT_PATH="$PWD/target/debug/kubelint"
bash .github/scripts/build-vsix.sh linux-x64 "$KUBELINT_PATH"
cd editors/vscode
unpacked="$(mktemp -d)"
trap 'rm -rf "$unpacked"' EXIT
unzip -q kubelint-linux-x64.vsix -d "$unpacked"
oldest="$(node -p 'require("./package.json").engines.vscode.slice(1)')"
for version in "$oldest" stable; do
  EXTENSION_PATH="$unpacked/extension" VSCODE_VERSION="$version" xvfb-run -a npm test
done
