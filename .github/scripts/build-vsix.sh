#!/usr/bin/env bash
# Usage: build-vsix.sh                          every .vsix of a release, from target/distrib
#        build-vsix.sh <platform> <kubelint>    kubelint-<platform>.vsix with that executable
set -euo pipefail

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
archives="$PWD/target/distrib"
cd editors/vscode
npm ci
npm run compile

package_with() {
  rm -rf bin
  mkdir bin
  cp "$2" bin/
  npm run package -- "$version" --target "$1" --out "kubelint-$1.vsix"
}

if [ $# -eq 2 ]; then
  package_with "$1" "$2"
  exit
fi

rm -rf bin
npm run package -- "$version" --out kubelint.vsix

unpacked="$(mktemp -d)"
trap 'rm -rf "$unpacked"' EXIT
for row in \
  "x86_64-unknown-linux-musl linux-x64 alpine-x64" \
  "aarch64-unknown-linux-musl linux-arm64 alpine-arm64" \
  "x86_64-apple-darwin darwin-x64" \
  "aarch64-apple-darwin darwin-arm64" \
  "x86_64-pc-windows-msvc win32-x64" \
  "aarch64-pc-windows-msvc win32-arm64"; do
  read -r target platforms <<<"$row"
  name="kubelint-$target"
  if [ -f "$archives/$name.zip" ]; then
    unzip -q "$archives/$name.zip" -d "$unpacked/$name"
    executable="$unpacked/$name/kubelint.exe"
  else
    tar -xzf "$archives/$name.tar.gz" -C "$unpacked"
    executable="$unpacked/$name/kubelint"
  fi
  for platform in $platforms; do
    package_with "$platform" "$executable"
  done
done
