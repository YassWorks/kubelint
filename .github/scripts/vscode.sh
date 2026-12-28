#!/usr/bin/env bash
set -euo pipefail

executable="$PWD/target/debug/kubelint"
display=""
unpack() { unzip -q "$1" -d "$2"; }
platform="$(node -p 'process.platform + "-" + process.arch')"
case "$platform" in
  linux-*) display="xvfb-run -a" ;;
  win32-*)
    executable+=.exe
    unpack() { "$SYSTEMROOT/System32/tar.exe" -xf "$1" -C "$2"; }
    ;;
esac

cargo build --locked --bin kubelint
bash .github/scripts/build-vsix.sh "$platform" "$executable"
cd editors/vscode
unpacked="$(mktemp -d)"
trap 'rm -rf "$unpacked"' EXIT
unpack "kubelint-$platform.vsix" "$unpacked"
export KUBELINT_PATH="$executable" EXTENSION_PATH="$unpacked/extension"
oldest="$(node -p 'require("./package.json").engines.vscode.slice(1)')"
for version in "$oldest" stable; do
  VSCODE_VERSION="$version" $display npm test
done
