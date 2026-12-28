<h1><img src="assets/github/readme-banner.svg" alt="kubelint" width="100%"></h1>

[![CI](https://github.com/YassWorks/kubelint/actions/workflows/ci.yml/badge.svg)](https://github.com/YassWorks/kubelint/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/YassWorks/kubelint)](https://github.com/YassWorks/kubelint/releases/latest)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)

**A fast, friendly linter for Kubernetes manifests.** The Ruff/ESLint experience, for
Kubernetes YAML.

> **Status: early development.** Code merged to `main` is released automatically every
> night, so versions move fast and anything may change before 1.0. Follow progress in
> [`docs/roadmap.md`](docs/roadmap.md).

## Quickstart

Install on Linux or macOS:

```bash
curl -LsSf https://github.com/YassWorks/kubelint/releases/latest/download/kubelint-installer.sh | sh
```

Install on Windows, in PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -c "irm https://github.com/YassWorks/kubelint/releases/latest/download/kubelint-installer.ps1 | iex"
```

If Microsoft Defender blocks that command, install from the release archive instead
([Getting started](docs/user/getting-started.md#install) says how).

The installer puts `kubelint` in `~/.local/bin` and adds that folder to your `PATH`.
Update it with `kubelint self update`.

Or install with [Homebrew](https://brew.sh) on macOS or Linux, and update with
`brew upgrade kubelint`:

```bash
brew install yassworks/tap/kubelint
```

Or run it with Docker, from the folder to lint:

```bash
docker run --rm -v "${PWD}:/src" ghcr.io/yassworks/kubelint check .
```

[Getting started](docs/user/getting-started.md#install) covers the release archives,
building from source, and how to uninstall.

Lint every Kubernetes YAML file under the current directory:

```bash
kubelint check .
```

kubelint searches directories for `*.yaml` and `*.yml` files, honoring `.gitignore` and
skipping hidden files and symbolic links, and
ignores YAML that is not a Kubernetes object (CI files, Helm values). For a directory
`k8s/` with two broken files, the output looks like this:

```text
$ kubelint check k8s
error[KL1002]: object `web-config` has no `kind`
 --> k8s/config.yaml:1:1
  |
1 | apiVersion: v1
  | ^^^^^^^^^^^^^^
  |
  = help: add the object's type, such as `kind: Deployment`
  = note: rule `missing-kind`

error[KL1001]: `Deployment` object has no `apiVersion`
 --> k8s/web.yaml:1:1
  |
1 | kind: Deployment
  | ^^^^^^^^^^^^^^^^
  |
  = help: add `apiVersion: apps/v1`
  = note: rule `missing-api-version`

error[KL0001]: invalid YAML: while parsing a block collection, did not find expected '-' indicator
  --> k8s/web.yaml:14:6
   |
14 |      targetPort: 8080
   |      ^
   |
   = help: fix the YAML syntax; kubelint skips this document until it parses
   = note: rule `invalid-yaml`

Found 3 errors. Checked 2 files and 2 objects in 2ms.
```

A few more things worth knowing:

- **Exit codes:** `0` when no finding reaches `fail-on` (`warning` by default, so
  `info` findings alone exit `0`), `1` when one does, `2` when kubelint could not run (a
  missing file, bad arguments). Use it as a CI gate as is.
- **Standard input:** `-` reads a manifest from stdin, for generated YAML:
  `kustomize build overlays/prod | kubelint check -`.
- **Helm charts:** a chart's `templates/` are not valid YAML before rendering, so
  kubelint skips them (and `Chart.yaml`) with a note. Lint the rendered output instead:
  `helm template charts/web | kubelint check -`.
- **Colors:** `--color auto|always|never`. `auto` colors a terminal and honors
  `NO_COLOR`.
- **Configuration:** a `kubelint.toml` (or `.kubelint.toml`) in the current directory or
  a parent picks the rules and the fail threshold:

  ```toml
  [lint]
  select = ["correctness", "security"]  # categories, code prefixes, codes or names
  ignore = ["KL2004"]
  fail-on = "error"                     # error | warning | info

  [lint.severity]
  KL3003 = "error"

  [files]
  exclude = ["vendor/**"]               # globs, relative to this file's directory
  ```

  `--select`, `--ignore`, `--fail-on` and `--kubernetes-version` replace the file's
  values for one run, `--config <path>` picks another file and `--isolated` ignores it.
- **Suppressions:** silence one finding with a comment naming the rule's code or name,
  and say why after `--`:

  ```yaml
  # kubelint-disable-next-line KL2001 -- the CNI plugin needs this
  privileged: true
  ```

  `# kubelint-disable-line <rules>` works at the end of a line and
  `# kubelint-disable-file <rules>` anywhere in a file, and a `kubelint/ignore`
  annotation silences rules for one object. `KL0001` cannot be suppressed, and a
  suppression naming an unknown rule is reported (`KL0003`), so typos do not go unnoticed.
  See [suppressions](docs/user/suppressions.md).
- **Output formats:** `--format json` prints one JSON document for scripts and
  `--format sarif` feeds GitHub code scanning, `--format github` annotates pull requests
  in GitHub Actions; see
  [output formats](docs/user/output-formats.md).
- **Autofix:** `kubelint check --fix` applies the safe fixes some rules offer (quoting an
  env value YAML reads as a number, for example) and reports what is left. `--diff`
  shows the fixes without changing anything. See
  [autofix](docs/user/autofix.md).
- **Editors:** `kubelint server` is a language server for any editor with an LSP
  client. It shows the findings of `kubelint check` in each open YAML document, with
  the settings of its workspace folder's `kubelint.toml`, and offers each fix as a quick
  fix. The
  [VS Code extension](https://marketplace.visualstudio.com/items?itemName=yassworks.kubelint)
  has kubelint inside, so it needs no other install. See
  [editors](docs/user/editors.md).
- **Rules:** `kubelint rules` lists every rule (`--format json` for scripts) and
  `kubelint rule KL1001` (or `kubelint rule missing-api-version`) explains one.

New to kubelint? The [getting started guide](docs/user/getting-started.md) walks through
installing it and reading its output, and [CI integration](docs/user/ci-integration.md)
shows ready-made pipelines. The [rule catalog](docs/rules/README.md) lists what is
implemented and what is planned.

## What it catches

- **Broken manifests:** missing fields, selectors that match nothing, invalid resource
  quantities, env values YAML reads as numbers or booleans, and
  [schema validation](docs/user/schema-validation.md) against the API of the Kubernetes
  version you choose: unknown fields, wrong types, and removed or deprecated APIs.
- **Security risks:** privileged containers, host namespaces and paths, dangerous
  capabilities, secrets in plain env vars, and (opt-in) running as root.
- **Reliability problems:** missing resource limits and requests, unpinned image tags,
  and more.

See the full [rule catalog](docs/rules/README.md).

## Why kubelint

- **Instant:** a single static binary written in Rust. No cluster, no runtime, and no
  network except for `kubelint self update`.
- **Zero config:** `kubelint check .` finds your Kubernetes YAML and skips everything else.
- **Precise:** every finding points at the exact line and column.
- **Explains itself:** every finding says what is wrong, why it matters and how to fix it.
- **Fits your workflow:** terminal, CI (SARIF, GitHub annotations, pre-commit) and your
  editor.

## Documentation

- [Getting started](docs/user/getting-started.md): install, first run, reading a
  finding, Helm and Kustomize.
- [Configuration](docs/user/configuration.md): config file, rule selection, flags and
  exclusions.
- [Suppressions](docs/user/suppressions.md): silencing findings with comments and
  annotations.
- [Autofix](docs/user/autofix.md): `--fix`, safe and unsafe fixes, fixing standard
  input.
- [CI integration](docs/user/ci-integration.md): GitHub Actions, GitLab CI, pre-commit.
- [Editors](docs/user/editors.md): the VS Code extension, Neovim and other LSP clients,
  quick fixes.
- [Output formats](docs/user/output-formats.md): human, JSON, SARIF and GitHub output.
- [Schema validation](docs/user/schema-validation.md): choosing the Kubernetes version,
  and what the schema rules check.
- [Pod Security](docs/user/pod-security.md): the rule for each `baseline` and
  `restricted` check, and how to turn on the `restricted` rules.
- [Vision](docs/vision.md): goals and non-goals.
- [Roadmap](docs/roadmap.md): what is being built, in order.
- [Architecture](docs/architecture.md): how it works inside.
- [Contributing](docs/CONTRIBUTING.md): build, test, add a rule.

## License

[MIT](LICENSE)
