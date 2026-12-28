#!/usr/bin/env bash
set -euo pipefail

tag="$(jq --raw-output .announcement_tag <<<"$PLAN")"
cd editors/vscode
npm ci --ignore-scripts
gh release download "$tag" --pattern '*.vsix'
npx vsce publish --oidc --skip-duplicate --packagePath ./*.vsix
