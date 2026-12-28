#!/usr/bin/env bash
set -euo pipefail

tag="$(jq --raw-output .announcement_tag <<<"$PLAN")"

publish() {
  npx vsce publish --oidc --skip-duplicate --packagePath "$@"
}

# How many files of this version users can install. Filter type 7 is the extension's name,
# flag 1 asks for its versions.
listed() {
  curl --silent --show-error --fail --max-time 30 \
    --header 'Accept: application/json;api-version=7.2-preview.1' --json \
    '{"filters":[{"criteria":[{"filterType":7,"value":"yassworks.kubelint"}]}],"flags":1}' \
    https://marketplace.visualstudio.com/_apis/public/gallery/extensionquery |
    jq --arg version "${tag#v}" '[.results[0].extensions[]?.versions[]
      | select(.version == $version and (.flags | contains("validated")))] | length'
}

wait_until_listed() {
  until count="$(listed)" && [ "$count" -ge "$1" ]; do
    echo "The Marketplace lists ${count:-?} of $1 files"
    sleep 30
  done
}

cd editors/vscode
npm ci --ignore-scripts
gh release download "$tag" --pattern '*.vsix'
files=(kubelint-*.vsix kubelint.vsix)

# The Marketplace accepts, then drops, files sent while it scans the first one of a version.
publish "${files[0]}"
wait_until_listed 1
publish "${files[@]:1}"
wait_until_listed "${#files[@]}"
