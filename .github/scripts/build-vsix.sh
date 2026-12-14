#!/usr/bin/env bash
set -euo pipefail

version="$(sed -n 's/^version = "\(.*\)"$/\1/p' Cargo.toml)"
cd editors/vscode
npm ci
npm run compile
npm run package -- "$version" --no-update-package-json
