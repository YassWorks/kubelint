# Conventions

How code, tests, docs, commits and pull requests are written in this repository. These
apply to every contributor, human or agent. When a convention is missing, follow what the
surrounding code does, then add the convention here.

## Rust code

- **Formatting:** `rustfmt` defaults. Never hand-format against it.
- **Lints:** the workspace lint set (see [Toolchain and lints](#toolchain-and-lints)) with
  warnings denied in CI. To silence a lint, use
  `#[expect(clippy::name, reason = "why this is fine here")]` on the smallest possible
  item, so the exception disappears when it is no longer needed. Never `#[allow]`, never
  crate-wide.
- **Naming:** types `UpperCamelCase`, functions and modules `snake_case`, rule structs
  named after the rule (`PrivilegedContainer` for `privileged-container`), rule files
  `snake_case` of the rule name (`privileged_container.rs`).
- **Errors:** library crates write their error types by hand: a `Display` impl and an
  empty `std::error::Error` impl. That is a few lines per type, so no `thiserror` (see
  [Dependencies](#dependencies)). Only the `kubelint` binary uses `anyhow`. Errors that
  reach the user say what happened and what to do.
- **No panics on user input.** No `unwrap()`/`expect()` on anything derived from files,
  config or arguments. `expect("reason")` is acceptable only for true invariants, and the
  message states the invariant.
- **Visibility:** keep things private by default. `pub` is a promise to other crates;
  `pub(crate)` is the default for helpers.
- **Doc comments** only when they add what the name and signature do not: an invariant,
  a unit, a Kubernetes or YAML behavior, when to use the item. No doc comment that
  restates the name (`/// The key node.` on `key: Node`). Each crate keeps its `//!`
  crate doc. Public functions with non-obvious behavior get a doc example.
- **Comments** explain what the code cannot show: Kubernetes behavior, a YAML spec
  quirk, a `saphyr-parser` detail, why a rule skips something. Link the Kubernetes source
  when the behavior comes from there. Default to one line; 3 to 4 lines only for such an
  external contract. Never comment self-explanatory code.
- **Comments describe the code as it is,** never how it got there. No "deliberately",
  "on purpose", "an earlier version", "X was tried", "X is worse than Y". State the
  behavior or the constraint, then stop.
- **Multi-line text lives in its own file,** never in a Rust string: rule explanations
  in `<rule_name>.md` next to the rule (`include_str!`), test inputs as fixture files,
  expected output as `insta` file snapshots. A one-line message wrapped with `\` is fine.
- **Performance:** compile regexes once (`std::sync::LazyLock`), avoid cloning YAML
  subtrees, borrow from the tree.
- **No `unsafe`** (forbidden at the workspace level).

**Why:** a source file should read as code. Comments that restate names and long text
blocks bury the logic.

**Rejected:** the `missing_docs` lint (it forces a restating comment on every public
item); rule explanations as raw strings (40 lines of Markdown inside a Rust file).

## Style

Write the shortest clear version. If 200 lines could be 50, rewrite them.

- **No ceremony.** One expression where it reads well, not three statements with
  throwaway names: `cx.report(cx.diagnostic(range, message).with_help(help))`.
- **No repeated work.** Compute a value once and name it. Two near-identical helpers in
  different files become one shared helper.
- **Typed, not stringly typed.** Kubernetes kinds, groups and other closed sets get a
  small type or helper in `kubelint_k8s` instead of string literals repeated across
  rules.
- **No borrow-checker escape hatches.** A lifetime error means the design is wrong:
  restructure instead of reaching for `.clone()`, `Rc<RefCell<_>>` or `'static`.

## Toolchain and lints

- The toolchain is pinned in `rust-toolchain.toml`, and `rust-version` in `Cargo.toml`
  equals it. Bumping it is its own `chore` PR that also fixes any new lints.
- Edition 2024, Cargo resolver 3.
- Workspace lints: `unsafe_code = "forbid"`, clippy `pedantic` as warnings with a short
  allow list in `Cargo.toml`, plus `unwrap_used`, `dbg_macro` and `todo` (tests are
  exempt through `clippy.toml`). CI denies all warnings.

**Why pinned:** a new Rust release adds lints, and an unpinned toolchain would turn CI red
overnight with no code change.

**Rejected:**

- Tracking `stable`. Always current, but CI results change without a commit.
- Default clippy only. `pedantic` catches real issues (casts, needless clones, missing
  `#[must_use]` on builders) and keeps the codebase uniform.

## Kubernetes correctness

- A rule's behavior must match what Kubernetes actually does. When in doubt, read the
  Kubernetes source or official docs and cite it in a comment.
- A rule that cannot decide (fields missing, unknown kind, templated values) stays
  silent. False positives are worse than false negatives.
- Rules that look at containers use `pod_spec().containers()` from `kubelint_k8s` so every
  workload kind and every container type is covered consistently.
- **Match Kubernetes' behavior, not its prose.** A message states the rule Kubernetes
  enforces in kubelint's own plain words, without upstream jargon ("RFC 1123
  subdomain") or upstream examples, because the help line gives the fix. A rule never
  pastes an upstream sentence into its own.

**Why:** the API server prints "prefix part a lowercase RFC 1123 subdomain must consist
of...", which is broken English, and its other syntax messages are long, full of jargon
and repeat what the help already says. "Explains itself" in [`vision.md`](vision.md) is
a product requirement, so a diagnostic has to read as one short sentence.

**Rejected:** quoting upstream text verbatim, so that a message matches what
`kubectl apply` prints. It is easier to compare, but it makes the worst messages
kubelint's own. Also rejected: quoting it only where it reads well, which leaves two
voices in one rule.

## Tests

- Every behavior change comes with tests. Every bug fix starts with a failing test.
- Anything whose output is text uses `insta` snapshot tests: rule results, renderers,
  CLI runs, YAML tree dumps. CLI tests run the real binary with `assert_cmd` and
  snapshot stdout, stderr and the exit code.
- Rule fixtures live in
  `crates/kubelint_linter/resources/test/fixtures/<category>/<CODE>.yaml`. The harness
  lints a fixture with only that rule enabled and snapshots the rendered findings.
- Pure logic (parsers, validators, selector resolution) gets table-driven unit tests.
- Tests live in their own files, never in a source file. Integration tests go in
  `crates/<crate>/tests/`. Tests that need private items go in `<module>/tests.rs`,
  declared with `#[cfg(test)] mod tests;`. Doc examples are the one exception.
- No inline snapshots (`@"..."`): expected output goes in `.snap` files.
- Rule fixtures contain both violating and passing cases, each preceded by a comment
  explaining the case.
- Fixtures include tricky inputs: non-ASCII text, flow-style YAML, multiple documents,
  every relevant workload kind.
- Update snapshots with `INSTA_UPDATE=always cargo test --workspace`, then read every
  changed `.snap` file before committing. Never commit `*.snap.new` files.

**Why snapshots:** a linter's output is "which findings, at which positions, with which
text". Hand-written assertions for that are tedious and brittle, and a rule's fixture
and snapshot double as documentation of its behavior.

**Why tests have their own files:** a source file holds only product code.

**Rejected:**

- Expected findings written inside fixtures, like rustc's `//~ ERROR`. Precise, but it
  needs a custom harness.
- Rust's usual inline `mod tests { ... }`. It puts test code below every module.

## Dependencies

- Pre-approved crates are listed in the root `Cargo.toml` (`[workspace.dependencies]`) and
  in `docs/architecture.md`. Use them through `{ workspace = true }`.
- A new dependency needs a justification line in the PR description and a row in the
  architecture dependency table. Prefer crates that are widely used, actively
  maintained, and licensed MIT, Apache-2.0, BSD, ISC, Zlib or Unicode.
- Do not add a dependency for something that takes under about 50 lines to write well.
- Never add a dependency with a copyleft license (GPL, AGPL, LGPL, MPL).

## Documentation

- **Where docs live:** contributor docs in `docs/`, user docs in `docs/user/`, the rule
  catalog in `docs/rules/`, the routine's manual in `docs/agent/playbook.md`. The root
  keeps only `README.md`, `CLAUDE.md`, `LICENSE` and `CHANGELOG.md`.
- **Same PR rule:** a PR that changes behavior updates the docs that describe it.
- **Decisions live in the doc they are about,** written as plain statements in the same
  PR as the change: a public contract in `docs/user/`, a design choice in
  `architecture.md`, a code or process rule in this file. Each decision gets a bold
  **Why:** line when the reason is not obvious and a bold **Rejected:** line naming the
  alternatives that lost, so nobody argues the question again. To reverse one, edit it
  in place and explain the reversal in the PR description. Write a decision down when it
  adds or replaces a core dependency, changes a public contract (CLI flags, config
  format, rule codes, output schemas), changes crate boundaries, or answers a question a
  newcomer would reasonably ask ("why is it like this?").
- **Prose style:**
  - Plain, direct sentences that make sense without prior context.
  - No dashes as punctuation: no em dash, no en dash, no hyphen standing in for one.
    End the sentence with a period and start a new one, or use a colon, a comma or
    parentheses. Compound words (`non-string`, `per-file`) are fine.
  - Use `code formatting` for commands, file paths, field names, rule codes.
  - Prefer short sections with headings and tables over long paragraphs.
- **Links** are relative so they work on GitHub and in a checkout.

## Commits and branches

- **Conventional Commits** for commit messages and PR titles:
  `type(scope): summary` in the imperative mood, under 72 characters.
  - Types: `feat`, `fix`, `docs`, `test`, `refactor`, `perf`, `chore`, `ci`, `build`.
  - Scope: the crate without the prefix (`yaml`, `linter`, `cli`...), `rules` for rule
    work, `agent` for `docs/agent/` updates, or omitted.
  - Example: `feat(rules): add KL2001 privileged-container`.
- PRs are squash-merged, so the PR title becomes the commit on `main`, and the release
  notes are built from these titles.
- Branches: `claude/<topic>` for agent work.

## Releases

- Every Monday at 00:17 UTC, `.github/workflows/weekly.yml` releases what was merged
  since the last tag, if it changed code (`crates/`, `Cargo.toml`, `Cargo.lock`,
  `rust-toolchain.toml`, `dist-workspace.toml`, and the container image's files:
  `.github/docker/`, `.github/scripts/publish-ghcr.sh`,
  `.github/workflows/publish-ghcr.yml`, and the VS Code extension's: `editors/vscode/`,
  `.github/scripts/build-vsix.sh`, `.github/scripts/publish-marketplace.sh`,
  `.github/workflows/publish-marketplace.yml`). Docs-only changes release nothing.
- The version comes from the commit titles since the last tag: a breaking change (`!`)
  or a `feat` bumps the minor version, anything else the patch version. Before 1.0, a
  breaking change never bumps the major version.
- The weekly job writes the version into `Cargo.toml` and `Cargo.lock`, adds a section
  built from the commit titles to `CHANGELOG.md`, commits `chore(release): vX.Y.Z` to
  `main`, tags that commit `vX.Y.Z` and pushes both at once. It pushes with the
  `RELEASE_TOKEN` secret: the default token cannot pass the `main` ruleset, and its
  pushes never start other workflows.
- The tag starts `.github/workflows/release.yml`, which builds archives for Linux, macOS
  and Windows, the shell and PowerShell installers, a Homebrew formula, the checksums
  and the VS Code extension's `.vsix` files (an `extra-artifacts` entry of
  `dist-workspace.toml`, built from those archives by `.github/scripts/build-vsix.sh`
  with the release version, which the `vscode` CI job also runs for its own platform), and
  publishes a GitHub Release with the tag's `CHANGELOG.md` section as notes. Then it
  commits the formula to the `YassWorks/homebrew-tap` repository with the
  `HOMEBREW_TAP_TOKEN` secret, a maintainer's token that can push there: the default
  token reaches only this repository. It also runs
  `.github/workflows/publish-ghcr.yml`, which puts the release's two Linux binaries in
  the image `ghcr.io/yassworks/kubelint` (`.github/docker/Dockerfile`, for x86-64 and
  ARM64) and pushes it tagged with the version without its `v` (`0.21.1`) and
  `latest`, and `.github/workflows/publish-marketplace.yml`, which uploads the release's
  `.vsix` files to the Visual Studio Marketplace.
- The Marketplace accepts the upload because of the Trusted Publishing policy of the
  `yassworks` publisher (https://marketplace.visualstudio.com/manage). It names this
  repository and `publish-marketplace.yml`, the workflow that uploads, not `release.yml`,
  which calls it: renaming that file needs a new policy. Only GitHub's own runners are
  accepted. The Marketplace scans each new version for several minutes, and drops without
  an error the files it receives while it scans the first one. The job therefore uploads
  one file, waits until it is listed, uploads the others, and waits until all of them are
  listed. When that job fails or times out, the GitHub Release is already out: fix the
  cause and rerun the failed job, which skips the files already uploaded.
- dist generates `release.yml` from `dist-workspace.toml`. Never edit `release.yml` by
  hand: its `plan` job, which also runs on every PR, fails when the file does not match
  the config. To change it, edit `dist-workspace.toml`, run `dist generate` with the
  dist version named in `cargo-dist-version`, and commit both. A dist version bump is
  its own PR and checks the installer facts in `docs/user/getting-started.md` again
  (What the installer writes, Uninstall). After the first release built with the new
  version, run `kubelint self update` from the release before it on Linux and Windows:
  the command relies on the installer's `KUBELINT_INSTALL_DIR` and
  `KUBELINT_NO_MODIFY_PATH` and on `dist-manifest.json`
  ([self update](architecture.md#self-update)).
- Nobody edits the version or `CHANGELOG.md` by hand, and nobody tags or releases by
  hand. Only the maintainer may run the weekly workflow by hand, for an urgent release.

**Why:** releases need no human step, and one release a week means one version to
follow, with the week's notes in one place. With the real version on `main`, source
builds report it too. dist builds the archives, installers and checksums from one config
file, and its installers write a receipt that records how kubelint was installed. A tap
of our own lets Homebrew users install and update kubelint with no review by Homebrew.
The image runs kubelint where CI jobs run in containers, and its Alpine base gives
GitLab CI the shell it runs a job's `script` with (the job sets `entrypoint: [""]`).
ghcr.io takes the push with the workflow's own token, and the Marketplace takes the
upload with a short-lived one, so neither needs a stored secret. The Marketplace lets VS
Code pick the file for each platform and update it. dist builds an `extra-artifacts`
entry in the global artifacts job it already runs, where the archives of every platform
are already downloaded, and uploads it with the other release files, so attaching the
`.vsix` files to the GitHub Release needs no job or permission of its own. Their names
have no version, so `releases/latest/download/kubelint-linux-x64.vsix` always serves the
newest one. The Windows ARM64 archive is built on GitHub's `windows-11-arm` runner, which
the `test` job also uses: pull requests only plan a release, so that job is what finds a
broken ARM64 build before the weekly release does.

**Rejected:**

- A release PR per release (release-plz, release-please). Every release needs its own
  PR, CI run and merge, by hand or through more automation.
- One release per merge. Ten releases in 25 minutes on 2026-11-17, each with a one-line
  note.
- One release a night. 21 versions in the 25 nights up to 2026-12-30.
- `0.0.0` on `main` with the version only in the tag. Source builds report `0.0.0`, and
  dist, which reads the version from `Cargo.toml`, cannot release the tag.
- Hand-written build and publish scripts. They offer no installers, and every release
  change means editing the workflow.
- Publishing the formula to homebrew-core. It takes only formulas that build from
  source, not dist's prebuilt binaries, and only projects with at least 75 stars, 30
  forks or 30 watchers (225, 90 or 90 when the owner submits it).
- Docker Hub for the image. It needs an account and a token.
- A `scratch` or distroless base. It has no shell, so GitLab CI cannot run a `script`
  in it.
- A separate workflow on `release: published`. The release is created with the default
  token, whose events start no workflows.
- A custom publish job that attaches the `.vsix` files to the GitHub Release. It needs a
  `contents: write` grant in `github-custom-job-permissions`, and it runs only after
  `host` has published the release.
- A Personal Access Token for the Marketplace. It is a stored secret that expires, and
  Azure DevOps retires the tokens that can publish on 2027-01-27.
- Building kubelint inside the image. It compiles again what the release already built,
  and the image would hold another binary than the archives.
- dist's default for Windows ARM64, a cross build on Linux. It installs `cargo-xwin`
  with no pinned version in every release.

## Workflows and scripts

- A workflow step that needs more than one line of shell calls a script in
  `.github/scripts/` (`run: bash .github/scripts/<name>.sh`). Inputs come in through
  `env`.

## Pull requests

- Use `.github/pull_request_template.md`. Every required section is filled.
- **One concern per PR.** One roadmap item, or one fix, or one docs topic.
- **Size:** aim for under about 400 changed lines, excluding snapshots and fixtures. If
  larger, split it unless the change is mechanical.
- No drive-by changes. Unrelated improvements go to the roadmap or a follow-up PR.
