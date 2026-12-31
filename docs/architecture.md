# Architecture

This document describes how kubelint is built. It is the map every contributor reads
before touching code. Each decision says why it was made and what was rejected. When the
code and this document disagree, fix one of them in the same PR.

## The pipeline

```text
 paths / stdin
      │
      ▼
 ┌─────────────┐  discover files, skip non-YAML, skip Helm templates      (kubelint CLI)
 │  discovery  │
 └─────┬───────┘
       ▼
 ┌─────────────┐  SourceFile { path, text }, LineIndex                    (kubelint_source)
 │   source    │
 └─────┬───────┘
       ▼
 ┌─────────────┐  YAML text ──► Vec<Document>, every node has a TextRange (kubelint_yaml)
 │    yaml     │  + comments (for suppressions) + parse errors
 └─────┬───────┘
       ▼
 ┌─────────────┐  Document ──► Object views (apiVersion, kind, metadata,  (kubelint_k8s)
 │     k8s     │  pod specs, containers). Non-Kubernetes docs are skipped.
 └─────┬───────┘
       ▼
 ┌─────────────┐  run enabled rules per object and across all objects,    (kubelint_linter)
 │   linter    │  apply config + suppression comments ──► Vec<Diagnostic>
 └─────┬───────┘
       ▼
 ┌─────────────┐  human (rustc-style) | json | sarif | github             (kubelint_output)
 │   output    │
 └─────┬───────┘
       ▼
   exit code 0 / 1 / 2                                                    (kubelint CLI)
```

Files are independent until the cross-object rules run, so parsing and per-object rules
run in parallel per file (`rayon`). Output is always sorted (files in argument order, the
files found in a directory by path, then byte offset, then rule code) so results are
deterministic regardless of thread scheduling.

## Crates

All crates live in `crates/` and are named `kubelint_*` (the CLI binary is just
`kubelint`, and the developer tasks are `xtask`). Every crate inherits version, edition and lints from the workspace.

| Crate | Responsibility | May depend on (internal) |
| --- | --- | --- |
| `kubelint_source` | `SourceFile` (with the `Encoding` it was read in), `FileId`, `TextRange`/`TextSize` (re-exported from `text-size`), `LineIndex` (byte offset ↔ line/column, UTF-8 and UTF-16 columns for the future LSP). | none |
| `kubelint_yaml` | Span-preserving YAML tree built from `saphyr-parser` events. Comment extraction. Kubernetes-compatible scalar typing. | source |
| `kubelint_diagnostics` | `Diagnostic`, `Severity`, `Label`, `Fix`, `Edit`, `Applicability`. Data only, no rendering. | source |
| `kubelint_k8s` | `Object` view over a YAML document, `GroupVersionKind`, workload helpers (`pod_spec()`, `containers()`), Kubernetes value parsers (quantities, image references, DNS-1123 names, label syntax). | source, yaml |
| `kubelint_schema` | The Kubernetes API schema of one version (`Schema`, `Shape`), read from the compact JSON form, a lookup by group, version and kind, and the validator that checks an object against it ([schema validation](#schema-validation)). | source, yaml, k8s |
| `kubelint_config` | Config file discovery and parsing (`kubelint.toml`, `.kubelint.toml`). Knows rule *selectors* as strings, not the rule registry. | source |
| `kubelint_linter` | `Rule` trait, `RuleMeta`, `Category`, the static rule registry, selector resolution, suppression comments and annotations, the lint engine (with the Kubernetes version it checks against), applying fixes (`Linter::fix`), all built-in rules, and the rule test harness. | source, yaml, k8s, diagnostics, schema, config |
| `kubelint_settings` | The settings of a run: finds and reads the configuration file, merges it with the flags into the enabled rules, `fail-on`, the Kubernetes version and the `[files] exclude` patterns (`Exclude`). Shared by the CLI and the language server. | source, diagnostics, config, linter, schema |
| `kubelint_lsp` | The language server (`kubelint server`): open documents, the settings of each workspace folder, diagnostics in the protocol's positions ([language server](#language-server)). | source, diagnostics, linter, settings |
| `kubelint_output` | Renderers: `human` (`annotate-snippets`), `json`, `sarif`, `github`. | source, diagnostics |
| `kubelint` | CLI: `clap` argument parsing, file discovery (`ignore` crate, Helm chart detection), stdin, orchestration, exit codes, and [`kubelint self update`](#self-update), the only code that uses the network. Thin. | all of the above |
| `xtask` | Developer automation run with `cargo xtask <task>`: `gen-rule-docs` writes `docs/rules/<CODE>.md`, `gen-corpus` writes the [benchmark corpus](#measuring-it), `import-schemas` writes `crates/kubelint_schema/schemas/` ([importing a version](#importing-a-version)), `e2e` checks rule fixtures against a real API server ([the fixture check](#the-fixture-check)). Not part of the release binary. | source, yaml, diagnostics, linter, schema |

**Why `kubelint_settings` is its own crate:** the language server must resolve settings
exactly like `kubelint check`, and the merge needs the rule registry, so it cannot live
in `kubelint_config`, which sits below `kubelint_linter`. Its errors are data, not
rendered text, because the CLI and the editor show them differently.

**Rejected:** a `settings` module in `kubelint_linter` (the lint engine would read files
and own `globset` for path matching, which is not linting); keeping it in the CLI and
having the language server call the binary (a second process per workspace, and
errors only as text); moving the registry down into `kubelint_config` (the config crate
would depend on every rule).

**Layering rule:** dependencies point downward in the table only. Lower crates never know
about higher ones. If a lower crate seems to need something from a higher one, the type
belongs lower, or the layering changes here first.

Publishing the CLI to crates.io means publishing every internal crate too. They are
internal, with no stability guarantee.

**Why one crate per layer:** boundaries are enforced by the compiler, crates compile in
parallel, and the language server will not pull in CLI-only dependencies.

**Rejected:**

- A single crate with modules. Module boundaries are not enforced.
- A few large crates such as `core` and `cli`. `core` becomes the tangle. Ruff and
  rust-analyzer use many small crates for this reason.

## Key design decisions

### Positions are byte offsets

Every location is a `TextRange` of byte offsets into the original file text. Line and
column numbers are computed only at the edges (rendering, SARIF, LSP) through `LineIndex`.

`saphyr-parser` reports positions as **character** indices, not bytes (verified on
2026-10-30 against version 0.3.3: a 2-byte `é` shifts later indices by one). The YAML
layer converts them to byte offsets. Every test file in `kubelint_yaml` must include
non-ASCII content to keep that conversion honest.

### Our own YAML tree

`kubelint_yaml` parses with `saphyr-parser`, the maintained successor of `yaml-rust`,
using its event stream, which carries a span for every scalar and collection boundary.
It builds its own tree and never exposes `saphyr` types, so the parser can be replaced
without touching rules:

```rust
pub struct Document { pub root: Option<Node>, pub range: TextRange }
pub struct Node { pub kind: NodeKind, pub range: TextRange }
pub enum NodeKind {
    Mapping(Vec<Entry>),   // entries in source order, duplicates kept (KL0002 needs them)
    Sequence(Vec<Node>),
    Scalar(Scalar),
    Null,                  // a missing value (`key:`); an explicit `~` is a plain scalar
}
pub struct Entry { pub key: Node, pub value: Node }
pub struct Scalar {
    pub value: String,
    pub style: ScalarStyle,     // plain, quoted, block
    pub tag: Option<ScalarTag>, // the type an explicit tag such as `!!str` gives it
}
```

**Why:** a linter must point at the exact key or value that is wrong, and must see the
file as written (duplicate keys, quoting style, comments). `serde_yaml` is archived and
drops positions. Typed Kubernetes structs drop positions and fail on exactly the broken input
a linter exists to explain.

**Rejected:**

- `saphyr`'s higher-level `MarkedYaml`. It has spans, but less control over duplicate
  keys, key spans and styles, and it would tie the public API to its types.
- `yaml-rust2`. Maintained, but its maintainers now focus on `saphyr`.
- Writing our own YAML parser. Maximum control, very high cost. Worth revisiting only if
  autofix or the language server proves the event stream insufficient.

Principles:

- **Every node knows its range,** including mapping keys, so a diagnostic can point at the
  key (`privileged`) or the value (`true`) as appropriate.
- **Collection ranges come from start and end events.** `saphyr-parser` gives
  `MappingStart`/`SequenceStart` an empty span, so the builder computes a collection's
  range from its first and last child.
- **Scalar typing follows Kubernetes, not YAML 1.2.** Kubernetes decodes YAML with a
  YAML 1.1 style library, where `yes`, `no`, `on`, `off`, `y` and `n` are booleans. The
  tree keeps the raw text and style, and offers `resolve_kubernetes()` helpers. This is
  what makes rules like KL1009 (`value: yes` in an env var) possible.
- **An explicit tag decides a scalar's type before its style and text do,** as in
  `resolve.go` of `go-yaml` v2: `!!str 8080` is a string and `!!int "3"` an integer.
  `!!binary`, `!!timestamp`, a lone `!` and every unknown tag (`!port`) give a string. A
  whole number under `!!float` stays an integer, as `!!float 3` reaches the server as the
  JSON number `3` (above 2^53 kubectl rounds it, which kubelint does not follow). Text that does not match its `!!int`, `!!float`, `!!bool` or `!!null`
  tag (`!!int abc`) makes kubectl refuse the document, so the builder reports a KL0001
  error at the text and drops the document, except when it holds a template placeholder
  (`has_placeholder`). A tag on a list or a mapping changes nothing.

  **Why:** the server accepts `data: {k: !!str 8080}`, so a KL1102 there is a false
  positive, and it rejects `data: {k: !!int "3"}`, which looks like a string.

  **Rejected:** reading the tag in each rule from the text before the value (every rule
  that reads a type would repeat it); keeping a document whose value does not match its
  tag and reporting the value as a wrong type (kubectl never sends the document, and a
  value in a custom resource would go unreported); reporting a mismatch only in documents
  that hold a Kubernetes object (KL0001 reports whatever kubectl cannot read in any YAML
  file, as for merge keys and the alias limits, so `!!int 1:30`, a base 60 number that
  only other YAML 1.1 parsers read, is reported in every file).
- **Aliases are resolved** to the anchored node, keeping the anchor's range. Manifests
  rarely use anchors, so this is simple and good enough until proven otherwise. An alias
  is expanded only within the limits below.
- **Comments are extracted separately.** The parser does not emit comments. A `#` that
  starts a line or follows whitespace, and is not inside any scalar's range, starts a
  comment to the end of the line. Suppression comments are read from that list.
- **Recovery after a syntax error.** `saphyr-parser` cannot continue after an error, so
  the document containing it is dropped and parsing restarts at the next document marker
  (`---` at the start of a line, which YAML never allows inside a scalar). Every other
  document of the file is still linted. Comments between the error and that marker are
  not reported, because scalar ranges there are unknown.
- **Quoted scalar ranges end at the closing quote.** `saphyr-parser` reports a quoted
  scalar's span running on over trailing spaces and a trailing comment, so the builder
  finds the closing quote itself.
- **`\'` in a double-quoted scalar reads as `'`,** as in libyaml and `go-yaml`, which
  kubectl and the API server use. `saphyr-parser` rejects it as an unknown escape, so
  when it reports an error at a double-quoted scalar, the builder rewrites each `\'` in
  that scalar to `\a` and parses again. Both escapes are two bytes, so no range moves.
  The builder then turns each BEL character that came from a rewritten escape back into
  `'`. The probe described below finds the later scalars to rewrite.

  **Why:** real manifests use it (the Kubernetes website has one), and kubectl accepts
  it, so reporting KL0001 there is a false positive.

  **Rejected:** forking or patching `saphyr-parser` (a maintenance burden for one
  escape); rewriting every `\'` in the file before parsing (outside double quotes it is
  two literal characters, so only the scalars the parser rejects are touched).
- **Tabs after a mapping's `:` separate the value,** as YAML 1.2 says and kubectl
  accepts (`name:<tab>web`). `saphyr-parser` rejects tabs alone before a value that
  starts with an ASCII letter, a digit, `-` or `_`, so when it reports that error, the
  builder rewrites the rejected run to spaces, one byte each, and parses again. The
  probe described below finds the later runs to rewrite. A tab after a `:` inside a
  quoted or block scalar, a quoted key, a comment or a later document keeps its tab.

  **Why:** kubectl accepts these files, so KL0001 there is a false positive that also
  drops the document from every other rule. The text of a scalar is read by rules and
  echoed in messages, so it must stay as written.

  **Rejected:** rewriting every such run from the error on (it changes the text of
  scalars, keys and later documents); rewriting one run per parse (one reparse of the
  file per run, quadratic in a file that uses tabs throughout).
- **One probe finds what to rewrite.** After the parser rejects a `\'` escape or a run of
  tabs, the builder parses a probe copy of the text with every candidate of both kinds
  rewritten. In the probe, a tab becomes a space and `\'` becomes `^'`, which is
  ordinary text in every kind of scalar and in an anchor name, and still closes a
  single-quoted scalar (`'C:\'`), so each scalar ends where it does in the real text. The
  builder then rewrites, in the real text, the escapes inside the probe's double-quoted
  scalars, and the tabs that a scalar of the probe starts right after. The probe ends at a
  line break, about twice as far into the text as the parser came, and at least 256 bytes
  further. When the probe has an error, often because it ends inside a flow collection, the
  builder parses it again up to that error: `saphyr-parser` reports nothing of a flow
  collection that may be a key when it finds an error in it. A probe never holds a
  directive line with non-ASCII text (`%FOO é`), since `saphyr-parser` reports wrong
  positions after one.

  **Why:** one parse per rejected place is quadratic: 5,000 lines with a `\'` took 9.6
  seconds. One probe for both kinds also covers a file that mixes them. The text that a
  probe reads doubles each time, so a long file takes few of them, and a small broken
  document does not cost a probe of the whole file.

  **Rejected:** a probe for each kind (each one stops at the first place of the other
  kind); writing `\a` in the probe (a single-quoted scalar that ends in `\'` would run on);
  finding the double-quoted scalars without the parser (a second YAML scanner).
- **A document stops at the alias and nesting limits kubectl enforces.** The builder
  counts, per document, the nodes the decoder of `go-yaml` v2 (what Kubernetes 1.34 to
  1.37 use) visits, including every node of each alias expansion. Each finished node
  stores that count and its nesting, so an alias is checked before the anchored subtree is
  cloned. The document is over the budget under the same rule as `decode.go`: more than
  100 alias visits, more than 1,000 visits in all, and an alias share above a ratio that
  falls from 0.99 (up to 400,000 visits) to 0.10 (from 4,000,000). A `<<` key is not
  counted, as in `go-yaml`, and a merge adds no nesting level, as in the JSON. The
  document is also over the limit when its collections nest deeper than 10,000 levels,
  an alias expansion included, which is what the JSON decoder kubectl runs next refuses.
  In both cases the builder reports a KL0001 error at the
  alias or collection that crossed the limit, drops the document and resumes at the next
  document marker.

  **Why:** kubectl refuses these files ("excessive aliasing", "exceeded max depth"), so
  they cannot be applied anyway, and a few hundred bytes of nested aliases or a 100 KB
  line of `- ` otherwise exhaust memory or the stack and abort the whole run, every other
  file included. The same numbers as kubectl mean kubelint neither reports a manifest
  kubectl accepts nor accepts one it refuses.

  **Rejected:** a fixed node count unrelated to kubectl (it would refuse or accept
  different files than kubectl); a time limit (it depends on the machine and cannot stop
  the memory growth before it happens); counting the nodes of an expansion by walking it
  (that is the cost the limit exists to avoid).
- **Merge keys (`<<`) are expanded when their mapping closes,** with the precedence
  `go-yaml` v2 gives them, which is what `kubectl` and the API server use. Only a plain
  `<<`, or one (quoted or not) with a lone `!`, `!!merge` or the verbatim
  `!<tag:yaml.org,2002:merge>`, is a merge key; an untagged `"<<"` or a local `!merge <<`
  is an ordinary key. The entries are written in document order and the last write of a
  key wins, so the builder replaces each `<<` entry in place by the entries of its source
  mapping (they keep the source's ranges, as an alias does). A key written before a `<<` that repeats it is overridden by
  the merge, and a key written after it overrides the merged one. In a sequence of
  sources the earlier source wins, so the builder lists the sources backwards. It then
  drops each entry that a later entry of another source overrides, so rules that read a
  key see the value the server gets, unless its own source repeats the key. Every entry
  has an `origin`: 0 when it is written in its mapping, otherwise a number shared by the
  entries of one merge source. KL0002 compares keys only within an origin, so it reports
  every key written twice (inside an inline source too, and around a merge) and never a
  key that only a merge repeats. A duplicate inside the value of an entry that a merge or
  a later key overrides is not reported, because the server never reads it. A mapping's
  range covers what it writes: the merged entries and a `<<` value written as an alias do
  not widen it. A `<<` value that is not a mapping or a sequence of mappings is refused
  by `kubectl`, so the builder reports a KL0001 error at the `<<` and drops the document.

  **Why:** every rule reads the tree as the server reads the object. Without the
  expansion, rules miss merged fields (a selector that `<<: *labels` fills) and report the
  `<<` key itself (KL1010) on files the server accepts.

  **Rejected:** the YAML 1.1 merge specification, where an explicit key always beats a
  merged one (`kubectl` lets a `<<` override a key written before it, so the tree would
  differ from what the server gets); keeping the `<<` entry and resolving it in each rule
  (every rule would repeat the precedence); expanding in `kubelint_k8s` views (KL0002 and
  the tree dump would still see `<<`); reporting duplicates on the expanded mapping alone
  (it cannot tell a key written twice from a key a merge repeats); keeping every
  overridden entry (rules would check values the server never reads).
- **Edits apply to the original text.** [Autofix](#autofix) changes the file by byte
  range, never by re-serializing the tree, so formatting and comments survive.

### Kubernetes object views, not typed structs

kubelint does **not** deserialize manifests into typed Rust structs (`k8s-openapi`
style). Typed structs throw away positions and fail on the very mistakes a linter must
report. Instead `kubelint_k8s` offers thin views over the YAML tree:

```rust
for obj in kubelint_k8s::objects(&document) { ... }   // expands `kind: List`
obj.kind()            // Option<&Node>: the value node, with its range
obj.gvk()             // Option<GroupVersionKind>, `v1` is the core group
obj.name()            // metadata.name
obj.pod_spec()        // Some(PodSpec) for Pod, PodTemplate, Deployment, StatefulSet,
                      // DaemonSet, ReplicaSet, ReplicationController, Job, CronJob
for c in pod_spec.containers() { c.kind(); c.name(); c.security_context(); }
                      // containers + initContainers + ephemeralContainers
c.security_setting(SecurityField::RunAsUser)  // the container's, else the pod's
```

Most security and reliability rules are "for every container, check X", so the workload
helpers are where the leverage is. A rule never hand-walks `spec.template.spec`.

**What counts as a Kubernetes object:** a document whose root is a mapping containing
`apiVersion` **or** `kind`. Documents with neither (GitHub workflow files, Helm
`values.yaml`, random config) are skipped silently, which is what makes zero-config
`kubelint check .` work. `kind: List` documents are expanded into their `items`.

**Object scope:** `Object::is_cluster_scoped` reads `cluster_scoped_group` in `gvk.rs`,
which names every built-in cluster-scoped kind with its API group, apart from
`BuiltinKind`, which holds only the kinds that rules check closely. A kind outside it,
such as a custom resource, counts as namespaced, because its scope is in its definition.
The list comes from API discovery on a server of each version of the window, started
with every group version served and every feature gate on: a copy of
`.github/scripts/e2e-apiserver.sh` whose `kube-apiserver` line also passes
`--feature-gates AllAlpha=true,AllBeta=true`, then `kubectl get --raw /api/v1` and
`kubectl get --raw /apis/<group version>` for every group version `/apis` lists, keeping
the resources without `/` in their name whose `namespaced` is `false`. Do not add the
flag to the script itself (see the lessons in `docs/agent/playbook.md`).

**Why:** the server ignores `metadata.namespace` on every cluster-scoped kind, not only
on the ones `BuiltinKind` lists, and KL1004 and KL1008 must agree with it. A `match` on
names costs nothing at run time, and the compiler rejects a name listed twice. The
discovery run checks the whole list, and the fixtures of KL1004 and KL1008 check a
sample of it (Node, RuntimeClass, CSINode) end to end.

**Rejected:** adding every cluster-scoped kind to `BuiltinKind` (it would also turn on
the name checks of KL1008 for them, which is a separate item); recording the scope in
the embedded schemas, from whether a kind's OpenAPI paths contain
`/namespaces/{namespace}/` (`kubelint_schema` depends on `kubelint_k8s`, so
`Object::is_cluster_scoped` could not read it, and every embedded file would need a new
format and a new import for about 40 names that change once in several releases).

**Name syntax:** `name_syntax` in `gvk.rs` lists the built-in kinds outside
`BuiltinKind` whose names KL1008 checks, with the syntax the server checks them
against: a DNS subdomain, a path segment for a CertificateSigningRequest, or a format of
the kind's own for an IPAddress (the address in canonical form), a StorageVersion
(`<group>.<resource>`) and a LeaseCandidate (a ConfigMap key). Every listed kind was
seen on the servers of the window: a dry run create
(`kubectl create --raw <resource path>?dryRun=All`) of a minimal object of each
creatable resource of every group version, named `a.b`, `a:b`, `1a`, `A`, `a_b`, 64
`a` and 254 `a`, on servers started with every feature gate on as for object scope.
A subdomain rejects exactly `a:b`, `A`, `a_b` and the 254 `a`. A kind with a format of
its own was then probed with the names its validation function tells apart (for an
IPAddress, 43 spellings of IPv4 and IPv6 addresses, which v1.35.12 judged as kubelint
does). Two kinds take their name from their `spec`: an APIService
(`<spec.version>.<spec.group>`) and a ClusterTrustBundle (`<spec.signerName with : for
/>:` and a DNS subdomain, or a DNS subdomain without a signer). They were probed on
v1.38.0 with names, prefixes with and without a name, and specs with and without a
group or a signer. A kind that is not listed, such as a core Event or a TokenReview, is
not checked.

**Why:** a wrong format is a false positive on a valid name, and several built-in kinds
have rules of their own (a LeaseCandidate takes a ConfigMap key, a ClusterTrustBundle
with a signer takes `:`), so each kind is checked only once a server has shown its
rule.

**Rejected:** treating every kind of the embedded schemas as a subdomain except a list
of exceptions (a kind missed by the probe, as LeaseCandidate first was, becomes a false
positive); adding the kinds to `BuiltinKind` (its table is for the kinds that rules
check closely, with a stable `apiVersion` for help texts).

### Rules

```rust
pub trait Rule: Sync {
    fn meta(&self) -> &'static RuleMeta;
    /// Called once per Kubernetes object.
    fn check_object(&self, cx: &mut ObjectContext<'_>) {}
    /// Called once per run with every object (cross-object rules like KL1004).
    fn check_all(&self, cx: &mut RunContext<'_>) {}
}

pub struct RuleMeta {
    pub code: &'static str,          // "KL2001"
    pub name: &'static str,          // "privileged-container"
    pub category: Category,          // Syntax | Correctness | Security | Reliability
    pub default_severity: Severity,
    pub default_enabled: bool,
    pub fix: Option<Applicability>,  // Safe | Unsafe, None when it offers no fix
    pub summary: &'static str,       // one line, shown in `kubelint rules`
    pub explanation: &'static str,   // markdown from <rule_name>.md: why, examples, fix
}
```

- Rules are unit structs, one per file:
  `crates/kubelint_linter/src/rules/<category>/<rule_name>.rs`, with the explanation in
  `<rule_name>.md` next to it.
- The registry is a single static slice in `rules/mod.rs`. Adding a rule takes the rule
  file and its `.md`, one line in the registry, one fixture, its snapshot and a row in
  [`rules/README.md`](rules/README.md). No test code: `rules/tests.rs` snapshots the
  fixture of every rule in the registry. [`CONTRIBUTING.md`](CONTRIBUTING.md) walks
  through it.
- Rules report through the context (`cx.report(...)`), never by returning errors. A rule
  that cannot evaluate (missing fields) reports nothing; missing required fields are a
  different rule's job.
- Rules are pure: no I/O, no global state, no config reading beyond what the context
  passes in. That keeps them parallel-safe and trivially testable.
- Codes, names and categories follow the policy in
  [`rules/README.md`](rules/README.md#codes-and-names). Both are permanent once released.

### Rule documentation pages

A rule's page is `RuleMeta::documentation`, the same text `kubelint rule` prints, plus the
[signal flag](brand.md) of the rule's severity, which `gen-rule-docs` adds. The test
`crates/xtask/tests/rule_docs.rs` regenerates every page in memory and fails when a
committed page differs, or when `docs/rules/` holds a page for a code that no rule has.

**Why a test:** CI already runs the tests on every platform, so a stale page fails CI
with no workflow change, and the check also runs locally with `cargo test`.

**Rejected:** a separate CI job that runs the generator and then `git diff --exit-code`
(one more job to keep in `ci-success`, and it does not run locally); writing the pages
from a `build.rs` (a build that writes into the source tree).

### Diagnostics and exit codes

A `Diagnostic` has a rule code, severity, message, a primary label (range + optional
short text), optional secondary labels, optional help text and an optional `Fix` (a set
of `Edit { range, replacement }` with an `Applicability`, `Safe` or `Unsafe`, see
[Autofix](#autofix)). Diagnostics are plain data in `kubelint_diagnostics`; rendering
lives in `kubelint_output`. The human renderer uses `annotate-snippets`, the renderer
rustc uses, for the familiar `error[KL2001]: ... --> file:line:col` layout.

When all labels of a finding are in one file, the renderer gets only the lines within 5
lines of the first and last line of a label (`excerpt.rs` in `kubelint_output`), and the
line numbers of its output are then corrected. The text is the same as with every line
between the labels, which `src/human/tests.rs` checks. A path or a label with a line break
in it could look like a numbered line, so such a finding gets every line.

**Why:** `annotate-snippets` visits every line it gets, also those it folds to `...`. The
labels of a KL1004 finding can be a whole file apart, so 10,000 duplicate objects in one
file took 16 seconds.

**Rejected:** one snippet for each label (it prints a second `::: file:line:col` line); a
renderer of our own (all of the layout, for one number per line).

Severities are `error`, `warning`, `info`. Each rule has a default, and users can
override it per rule. The run fails when any diagnostic is at or above `--fail-on`
(default `warning`).

**Why severities:** Kubernetes users expect errors and warnings, and some rules are
advisory by nature.

**Why warnings fail by default:** a linter that does not fail CI rarely gets acted on.

**Rejected:**

- No severities, every finding fails (Ruff, kube-linter).
- `miette` for rendering. More opinionated; `annotate-snippets` matches rustc exactly
  and is what Ruff uses.
- Warnings never fail by default (ESLint). It makes kubelint easy to ignore in CI.

| Exit code | Meaning |
| --- | --- |
| 0 | No diagnostics at or above the fail threshold. |
| 1 | Lint findings at or above the fail threshold. |
| 2 | kubelint itself failed: bad arguments, unreadable config, I/O error. |

Invalid YAML is a finding (KL0001), not an exit-code-2 error, because it is a problem in
the user's files rather than in kubelint.

A file is read as kubectl reads it (`SourceFile::decode`): as UTF-16 after a UTF-16
byte order mark, otherwise as UTF-8, and each sequence that does not decode becomes
U+FFFD, as kubectl stores it. KL0004 reports each replacement, the rest of the file is
checked as usual, and the engine drops the fixes of such a file, because writing its
text back would replace those bytes too. `--fix` writes a UTF-16 file back in UTF-16.
Positions are offsets into the decoded text, so in a UTF-16 file or after a replaced
sequence they are not offsets into the file's bytes.

**Why:** kubectl applies a manifest saved by Windows PowerShell 5.1 (`>` writes UTF-16)
or by an editor set to Latin-1, so such a file must not stop the run or hide the results
of the other files. A byte that does not decode changes what the cluster stores (`café`
becomes `caf�`), which is worth a finding, while a UTF-16 file that decodes is read
exactly.

**Rejected:** one finding for the whole file and no other check (the rest of the file
goes unchecked although kubectl applies it); a finding for every UTF-16 file (kubectl
reads it exactly, so there is nothing to fix); reporting the bytes as KL0001 (kubectl
parses such a file, so the fixture check, which holds KL0001 to kubectl's parse errors,
would disagree).

### Autofix

A rule offers a fix by attaching a `Fix` to its diagnostic: edits by byte range on the
original text (never a rewrite of the tree, so comments and formatting survive) and an
`Applicability`. `RuleMeta` carries `fix: Option<Applicability>`, the applicability of
the fixes the rule offers (`None` when it offers none), so `kubelint rules` and the
rule's page can say so. The user contract of `--fix` goes into `docs/user/autofix.md`
with the CLI item.

**What makes a fix safe.** A fix is `Safe` when it changes only the reported node and the
text it writes has one reading: the object the server receives is the one the file
already spells out, with nothing guessed and no runtime behavior changed (quoting
`value: 8080` keeps the characters the user wrote). Anything else is `Unsafe`: a fix that
picks among readings (renaming a misspelled key to the suggestion), adds a field or
changes what a container may do (`allowPrivilegeEscalation: false`). Quoting is safe
only for a plain string field: the server decodes a `byte` or `date-time` string (see
the schema storage below), so quoting `1234` in Secret `data` stores other bytes, and
such a field gets no quote fix. `--fix` applies safe fixes only, `--fix --unsafe-fixes`
applies both. A fix never touches text outside the object of its finding. A fix that
writes a line break writes the file's line ending:
the one that ends the file's first line (`\r\n` or `\n`), or `\n` in a file of one line.
The rule context offers it, so no rule looks for it itself.

**Applying the fixes of a file** is `Linter::fix(&self, file, applicability)` in
`kubelint_linter`, which returns `Result<Fixed, FixError>`. `Fixed` holds the new text,
the findings whose fixes were applied and the findings left in the new text, with
positions in that text. It lints the file alone, so every label has `FileId(0)`, and a
caller that lints several files sets its own id. The CLI and the language server both
call it.

1. Keep the diagnostics whose fix has the wanted applicability (`Unsafe` allows both), in
   the engine's order (byte offset, then rule code).
2. Apply each fix whole or not at all. A fix is skipped when any of its edits overlaps an
   edit already taken in this pass. Two edits overlap when their ranges share a byte, or
   when both insert at the same offset or one inserts strictly inside the other; edits
   that only touch end to start do not overlap. The skipped finding gets its chance in
   the next pass.
3. Lint the new text again with the same linter, and repeat. Each pass lints the whole
   file again, because positions move and a fix can make another finding disappear or
   appear. The loop ends when the lint offers no fix to apply.
4. Two outcomes are kubelint bugs and give a `FixError`: the lint after the tenth pass
   still offers a fix to apply (the fixes do not converge), or a pass leaves more KL0001
   findings than the text before it (a fix broke the YAML). The error names the rules of
   the last pass.

A `FixError` leaves that file unchanged and does not stop the run: the other files are
still fixed and written, the failed file's findings are reported from its original text,
the error goes to stderr with the file's path, and the run exits with code 2. `--diff`
shows no diff for that file. The language server offers no "fix all" for it, and its
quick fixes, which apply one fix each, stay.

**Why:** applying every non-overlapping fix in one pass and linting again is Ruff's
approach, and Ruff also keeps the original text when a fix breaks the syntax. It needs
no knowledge of how two rules interact, and a fix that makes another unnecessary leaves
nothing to fix in the next pass. The YAML check catches an edit that breaks indentation
or quoting, which is the most likely way a fix goes wrong in YAML.

**Rejected:** applying fixes one at a time with a lint after each (one full lint per fix);
merging overlapping edits (the result is text no rule wrote); writing the file after a
failed convergence (a fix that oscillates is wrong, so its output cannot be trusted);
Ruff's limit of 100 passes (kubelint's fixes do not chain that far, and a lower limit
reports a loop sooner); keeping the text of the last pass without a word (a bug would go
unseen); stopping the whole run at the first `FixError` (one bad fix would block the
fixes of every other file).

**Aliases and merge keys.** An alias and the entries of a `<<` merge keep the range of
the anchored text, so an edit for a finding on the copy changes the anchor and every
other user of it. `kubelint_yaml::Parse` lists the ranges of anchored nodes that an alias
or a merge key refers to. The engine removes the `Fix` of every diagnostic with an edit
that touches one of them: an edit that shares a byte with the range, or inserts inside it
or at either of its ends (a mapping's range ends at its last child, so a line appended to
an anchored `securityContext` inserts at its end). This happens after suppressions and
before sorting. The finding stays and is not marked as fixable.

**Why:** a fix is checked for one place, and its safety does not carry to the other users
of the anchor (quoting an anchored `8080` for an env value also turns a `replicas: *port`
into a string). Removing the fix in the engine means the CLI, the end to end check and the
language server all see the same thing.

**Rejected:** applying the edit anyway (it changes fields no rule looked at); expanding
the alias in place (it rewrites the user's structure, which is not a fix for the finding);
a check inside each rule (every rule with a fix would repeat it).

**What `--fix` touches.** Only findings that reach the output: suppressed findings
(comments or `kubelint/ignore`) and findings of disabled rules are never fixed. Findings
below `--fail-on` are fixed like the others, because the threshold decides the exit code,
not what is worth fixing. A file is written only when its text changed, in place, through
`std::fs::write`, which keeps its permissions.

The CLI lints every file once, as `check` does, and calls `Linter::fix` only for the
files with a finding whose fix the run allows. A file whose fixes succeed but that
cannot be written is treated like a `FixError`: its findings come from its original
text, the error goes to stderr and the run exits with code 2. The human and GitHub
summary line ends its count with `after fixing N findings` (`Found 1 error after fixing
2 findings.`), so the line still starts with `Found` or `All checks passed`.

**Why:** most files of a repository have nothing to fix, and `Linter::fix` lints its
file again; calling it for those files would double the run's work for nothing.
Keeping the start of the summary line keeps it easy to grep in CI logs.

**Rejected:** calling `Linter::fix` on every file (twice the lint time on a repository
with few fixes); a separate `Fixed N findings.` sentence before the count (two
sentences that both describe the findings).

`--diff` cannot be combined with `--fix`, `--format` or `--fail-on`, and
`--unsafe-fixes` needs `--fix` or `--diff`. The diff names each file by the path
kubelint printed for it, on both header lines (`--- k8s/web.yaml`, `+++ k8s/web.yaml`),
with three lines of context, so it applies with `patch -p0` for files below the current
directory. A count line goes to stderr (`Would fix 2 findings in 1 file.` or
`Nothing to fix.`), so stdout stays a diff that tools can read.

**Why:** `--fix --diff` would mean both writing and not writing, and `--diff` prints no
findings, so a format or a threshold for them would be ignored. Without the count line,
a run with nothing to fix prints nothing at all. `similar`
(Apache-2.0) is already in the lock file through `insta`, and a correct unified diff
with hunks and the `\ No newline at end of file` marker is far more than 50 lines.

**Rejected:** accepting `--fix --diff` as a diff that writes nothing (one of the two
flags would be ignored without a word); `a/` and `b/` prefixes as in `git diff` (they need
`patch -p1` and name paths that do not exist); writing a diff by hand.

**Output and exit code.** After fixing, kubelint reports the findings left in the fixed
text, in the chosen format, with positions in the fixed text, and the exit code follows
those findings and `--fail-on` as for `check` (2 if any file had a `FixError`). The human
summary adds how many findings were fixed. The machine formats list only the remaining
findings, so their schemas do not change.

- `--diff` computes the fixes `--fix` would apply (with `--unsafe-fixes`, the unsafe ones
  too) without `--fix` being given, writes nothing, and prints a unified diff of every
  file that would change to stdout and no findings. It exits 1 when some file would
  change, 0 when none would, 2 on an error.
- Standard input (`-`) with `--fix` writes the fixed text to stdout and the remaining
  findings to stderr, in the chosen format, so `kubelint check --fix - < in.yaml >
  out.yaml` works as a filter. On a `FixError` it writes the original text to stdout and
  the error to stderr, and exits 2, so the filter never empties the file. With `--diff`,
  it prints the diff for `<stdin>`.

**Why:** reporting what is left keeps `--fix` useful in CI (the job fails on what a human
must still fix) and keeps one meaning for every output format. `--diff` exits 1 on a
change so a CI step can check that a pull request leaves nothing to fix. The standard
input behavior matches Ruff, so an editor or a pipe can use it.

**Rejected:** printing the fixed findings in the machine formats (a schema change for
something only a human reads); refusing `--fix` on standard input (it rules out the filter
use); a `fix` key in `kubelint.toml` (writing files is a decision for each run, and a
config file that makes `kubelint check` write would surprise a CI job).

**Marking what `--fix` can fix.** Human output marks every finding with a fix by a
`fixable with` note naming the flags that apply it (`--fix`, or `--fix --unsafe-fixes`
for an unsafe fix). The summary line counts them in a clause after the finding counts:

``Found 3 errors, 2 fixable with `--fix` and 1 with `--fix --unsafe-fixes`.``

GitHub output has no marker and no count. A finding whose fix the engine removed (an
aliased anchor) has no fix, so it gets no marker.

**Why:** the marker tells the reader the exact command. `--unsafe-fixes` needs `--fix`
or `--diff`, so a plain `check` cannot say which fixes the user would accept, and
showing both kinds with their own flags leaves that choice to the reader. After `--fix`,
only the findings whose fixes it did not apply keep a marker, which is what is left for
`--unsafe-fixes`.

**Rejected:** marking unsafe fixes only when `--unsafe-fixes` is given (it cannot be
given without fixing); Ruff's `[*]` before the message (a symbol to learn, where a note
says it in words); a count in GitHub annotations (an annotation cannot run a command);
the count in parentheses after the finding counts (`2 warnings (4 fixable)` reads as if
it counted the warnings).

**Checking a fix end to end.** A fix is right only if the server agrees. The fixture
check (`cargo xtask e2e`) gains a second step for every case that the rule reports with a
fix and that has no `# e2e-skip` marker for the server's version. It applies that rule's
fixes, safe and unsafe, to the case alone with `Linter::fix`. Every finding whose fix was
applied must be gone (findings without a fix may stay), and the fixed text is sent to the
API server with the rule's command. The server must judge the fixed case under the same
"judged the case when" column as the case itself, and give none of the rule's needles (for
a Pod Security rule, name none of its checks). A fixed case the server rejects at an
earlier stage, or that keeps a needle, is a disagreement, so a fixture case with a fix is
checked twice. The run prints the second verdict with `(fixed)` after the case's place.
A rule whose cases are stored (KL1004) sends its fixed cases with a dry run of
`kubectl create`, so a fixed case is never stored and no later case meets it.

**Why:** the fixtures already hold the cases that carry fixes, so every fix is checked
on every version of the window with no new examples.

**Rejected:** snapshots of the fixed text alone (they show what the fix writes, not that
the server takes it); a separate set of fix examples (it drifts from the fixtures);
requiring the rule to report nothing in the fixed case (a case can hold several findings,
and some of them have no fix).

### Language server

`kubelint server` speaks the Language Server Protocol over stdin and stdout, from the
`kubelint_lsp` crate. The protocol layer is `lsp-server` (the crate rust-analyzer
publishes from its repository), and the message types are `gen-lsp-types` with its
`url` feature, imported under the name `lsp-types`. Ruff's server uses the same pair.

**Threading.** `lsp-server` runs its own threads that read stdin and write stdout, and
hands each message to the server through a `crossbeam-channel` channel. One main thread
owns the state: the open documents (their full text and version), the settings of each
workspace folder, and one `Linter` per settings. It handles messages in the order they
arrive, and lints a document on that thread when it is opened, changed or saved, then
publishes its diagnostics. Nothing else writes to stdout, which carries the protocol:
logs go to stderr.

**Text and positions.** Documents are synced whole (`TextDocumentSyncKind::Full`), so a
change carries the new text. Positions are 0-based. The server picks UTF-8 positions
(`positionEncoding`) when the client offers them, since `LineIndex` already counts UTF-8
columns, and uses UTF-16 otherwise, the protocol's default.

**Why:** a release build lints a 4 object file in 4 ms and a file of 960 objects
(20,460 lines) in about 40 ms with every rule enabled, as the CLI's summary line
reports, so a lint on the main thread finishes before a handoff to another thread
would make a difference, and a single owner of the state needs no locks. `lsp-server`
is synchronous like the rest of kubelint. A scratch server with `lsp-server` 0.10.0
and `gen-lsp-types` 0.11.0 answered `initialize` and `shutdown` and received
`didOpen`. Counted with `cargo tree -e normal`, that pair pulls in 45 crates with the
`url` feature, against 51 for `tower-lsp-server` 0.23.0 with Tokio, its default
runtime. `lsp-server` and `tower-lsp-server` are MIT or Apache-2.0, and `gen-lsp-types`
is MIT. Full sync keeps one way of building a document's text, and a manifest is small
enough to send whole. UTF-8 positions, where the client supports them, avoid a
conversion for every diagnostic.

**Rejected:** `tower-lsp` (no release since 0.20.0 in August 2023) and its community
fork `tower-lsp-server` (an async runtime, Tokio by default, for work that never waits
on I/O); `async-lsp` (async too, and it still requires the old `lsp-types` 0.95);
`lsp-types` 0.97 (no release since June 2024, while rust-analyzer and Ruff moved to
`gen-lsp-types`); a pool of lint threads with cancellation, as Ruff schedules its work,
or a delay before linting a change (worth it only once a measurement shows that linting
one file blocks typing); incremental sync (every edit range must be turned into bytes
and applied, while a manifest is small enough to resend whole); always UTF-16 (a
conversion for every position, even for a client that accepts UTF-8).

**Settings.** A document is linted with the settings `kubelint check` would use when run
in the innermost workspace folder that holds it: the `kubelint.toml` or
`.kubelint.toml` found from that folder upwards, with no flags. A document outside every
folder uses its own directory, and one that is not a file (an unsaved buffer) the first
folder, or the server's working directory when there is no folder. Settings are loaded
the first time a document needs them and kept until a configuration file changes, which
drops them all and lints every open document again. A change is known from
`workspace/didChangeWatchedFiles`, which the server registers for `**/kubelint.toml`
and `**/.kubelint.toml` after `initialized` when the client supports dynamic
registration of it, or from a `didSave` of a configuration file. Clients resolve those
patterns inside the workspace folders, so a configuration above a folder or next to a
document outside every folder applies after a server restart. A document that
`[files] exclude` lists gets an empty list of
diagnostics. A configuration that cannot be used is shown as an error message
(`window/showMessage`, with the file, line and column), once until the next reload, and
its documents get no diagnostics, as `kubelint check` lints nothing then. Only documents whose language is
`yaml` are linted, and a closed document's diagnostics are cleared.

**Why:** the workspace folder is where a user runs `kubelint check`, so the editor and
CI agree on the rules. Clients send `didSave` only for the documents their selector
covers, so VS Code with the extension and Neovim, which cover YAML only, never send it
for `kubelint.toml`. Watching the files is the protocol's way to learn about a file the
client does not sync, and it also sees changes made outside the editor (`git checkout`).

**Rejected:** looking for the configuration from each document's own directory (two
documents of one repository could get different rules than `kubelint check .` gives
them); linting with the default rules when the configuration is invalid (the editor
would show findings that CI does not); reloading on `didSave` only (a change to
`kubelint.toml` applied only after a server restart in VS Code and Neovim); the
extension syncing `kubelint.toml` as a document (it helps VS Code only, and the server
would lint a TOML file's text); watching the files from the server itself (a file
watcher dependency and a thread, while the client already watches the workspace
folders, and a server cannot know whether a client that turns watching off, as Neovim
on Linux does, has a cheap way to watch).

**Code actions.** Each document keeps the findings of its last lint with their
published form. A `textDocument/codeAction` request gets, for every finding whose
range touches the requested one, in the findings' order: the finding's fix, if it has
one, and a comment `# kubelint-disable-next-line <CODE>` inserted above the finding's
first line (after a byte order mark on the first line) with that line's indentation and
the file's line ending (`SourceFile::line_ending`, which the rule context uses too).
One comment is offered per rule and line. Before offering it, the server lints the text
with the comment added: the comment is offered only when that silences the rule's
findings on that line and leaves every other finding as it was. A comment is therefore
not offered for KL0001, which cannot be silenced, for a line that continues a quoted or
plain scalar of several lines (the comment would become part of the text, or break the
YAML), or for a line that holds only a comment (`next-line` skips it). All are `quickfix`
actions, and a safe fix is the preferred one. An unsafe fix says so in its title
(`Fix privilege-escalation-allowed (KL2002, unsafe)`), since the editor applies it on a
click. A request whose `only` names kinds gets the actions of those
kinds and of the kinds below them (`source` holds `source.fixAll.kubelint`), as the
protocol defines kinds, and a request without `only` gets every kind. The server offers
code actions only to a client that declares `codeActionLiteralSupport`, since it
answers with code action literals, and to such a client it names the kinds it answers
with (`codeActionKinds`: `quickfix` and `source.fixAll.kubelint`).

**Why:** the requested range is compared with each finding's range in the protocol's
positions, which the diagnostics already carry, so no position is turned back into a
byte offset. A comment on its own line silences the finding without touching the line
the user wrote. Checking the commented text with the linter catches every shape where
YAML or the suppression rules make the comment useless, without a rule for each shape,
and costs one lint per finding in the requested range, usually one. Keeping the
findings avoids a lint per request for the fixes, and an editor may ask for code actions
whenever the cursor moves.

**Rejected:** a `# kubelint-disable-line` comment at the end of the line (it would land
inside a quoted or flow scalar that continues on the next line); listing the unsafe
shapes by hand (the review of this feature found five, each a different YAML or
suppression detail); rebuilding the fixes from the `context.diagnostics` the client
sends back (the fix would have to travel in each diagnostic's `data`, while the stored
findings already hold it); offering unsafe fixes only behind a setting (the title
already warns, and `--fix --unsafe-fixes` is one flag away in the CLI).

**Fix all.** After the quick fixes, a `source.fixAll.kubelint` action applies every safe
fix of the document, whatever the requested range: `Linter::fix` with `Safe`, as
`kubelint check --fix` runs it, so both give the same text. It is one edit that replaces
the text between the first and the last byte that differ. It is offered only when a
stored finding has a safe fix and `Linter::fix` returns a changed text, so a document
whose fixes fail (a `FixError`) gets none. A request that the client sent on its own
(`triggerKind` `Automatic`) without `only` does not get it.

**Why:** `source.fixAll` is the kind editors run on save (VS Code's
`editor.codeActionsOnSave`), and naming the server under it, as ESLint
(`source.fixAll.eslint`) and Ruff (`source.fixAll.ruff`) do, lets a user turn on kubelint
alone. Calling `Linter::fix` keeps one fix loop for the CLI and the editor. One edit
around the changed bytes leaves the rest of the document untouched. Building the action
runs the whole fix loop, about 50 ms for a 960 object file of 20,460 lines with one
safe fix, and VS Code 1.151 sends an automatic request without `only` after each edit
and cursor move. On save it sends `only: ["source.fixAll.kubelint"]` once the server
names its kinds, while with a capability of only `true` its save request looked like
the automatic ones, so naming the kinds is what lets the server tell them apart. A request the user made without `only`
(Neovim's `vim.lsp.buf.code_action()`) still gets the action. ESLint's server also
builds its fix all action only for a request that names it.

**Rejected:** replacing the whole document (an edit of every line for a change of a
few); one edit per applied fix (a later pass edits the text of an earlier one, so the
edits would need to be rebased onto the original text); building the action for every
request and keeping it until the next lint (each keystroke lints again, so it adds a fix
loop to every edit while the user types); computing the edit in `codeAction/resolve` (a
second request to handle, for a cost that only explicit requests pay now); including
unsafe fixes (a save must not change what a container may do).

**Robustness.** Notification params that do not parse are logged to stderr and dropped,
since a notification gets no reply, and a change that is not the whole document is
logged and ignored. After `shutdown`, requests get `InvalidRequest` and notifications
are dropped until `exit`. `kubelint server` exits with code 0 when `shutdown` came
before `exit` (or before the client closed the connection), 1 otherwise, as the
protocol asks, and 2 when the connection breaks.

### VS Code extension

`editors/vscode/` holds the VS Code extension, written in TypeScript. It is a client
only: on the first YAML document it starts `kubelint server` through
`vscode-languageclient` and passes it every `yaml` document that is a file or still
untitled (not the read-only copies an editor shows, such as the old side of a diff), so
the findings, the quick fixes and the choice of settings are the server's. The
executable is the `kubelint.path` setting. When it is empty, it is the copy inside the
extension (`bin/`), or `kubelint` on `PATH` in the extension without one. Changing the
setting restarts the server, one restart after the other. If the server cannot start, an
error message names the command and the setting, after the client library's own message.
The kubelint output channel names the executable at each start, and
`kubelint.trace.server` logs the protocol messages there.

esbuild bundles the extension into one `out/extension.js`, and `vsce` packages it with
no `node_modules`, next to a copy of the repository's `LICENSE`. TypeScript checks every
file and compiles the tests into `out/tsc/`, which the `.vsix` leaves out. Each release
has one `kubelint-<platform>.vsix` per VS Code platform it has a binary for, with that
binary in `bin/`, and `kubelint.vsix` without one for the other platforms. The Linux
binaries are static, so the `linux` and `alpine` files hold the same one. The
`package.json` version stays `0.0.0` in the repository: each release packages the
extension with its own version, attaches the files to the GitHub Release and uploads them
to the Visual Studio Marketplace ([releases](conventions.md#releases)), so the extension
and the binary of one release share a version. The oldest VS Code the extension supports
is `engines.vscode` (1.91, the minimum of `vscode-languageclient` 12).

The `vscode` CI job runs `.github/scripts/vscode.sh` on Linux, macOS and Windows. It
builds kubelint, packages it into the `.vsix` of the runner's platform, unpacks that file
and runs `src/test/` with `@vscode/test-electron` (under `xvfb-run` on Linux), in the
oldest supported VS Code and the latest stable one. No kubelint is on `PATH`, so the
tests fail when the copy inside the extension does not start. The tests:

- open `test-workspace/pod.yaml`, whose `kubelint.toml` selects only KL1009, wait for
  that single finding, apply its preferred quick fix and wait for the finding to go;
- ask for the `source.fixAll` actions of the same file, check that the only one is
  `source.fixAll.kubelint`, apply it and wait for the finding to go;
- set `kubelint.path` to a missing command, then to the absolute path of the kubelint
  the job built, then to the missing command again, and wait each time for the
  diagnostics to be cleared or the finding to come back;
- open the same text as an untitled YAML document, which gets the finding, and as plain
  text, which gets none.

Each runner uploads its `.vsix` as a workflow artifact.

**Why:** the server already decides everything an editor shows, so a thin client keeps
one implementation for every editor. `vscode-languageclient` is the library Microsoft
maintains for the protocol on the VS Code side. One bundled file loads faster than the
185 JavaScript files of `vscode-languageclient` and its dependencies, and `vsce` itself
recommends bundling: an unbundled `.vsix` holds about 370 files, against 8. Testing the
unpacked `.vsix` checks what users install, and the oldest and newest VS Code catch an
API used beyond `engines.vscode`. Restarts are chained because two changes in a row
otherwise stop a client that is still starting, which made the restart test fail once
in a few runs. With kubelint inside, installing the extension is the whole setup, and it
works offline. The extension always runs the binary it was released and tested with, and
an extension update brings the new rules.

**Rejected:** requiring a separate kubelint install (someone who finds the extension in
VS Code gets an error first); preferring `kubelint` on `PATH` (an old or broken install
there changes or stops the findings, and extension updates no longer reach the editor);
downloading kubelint on first start (network access and a release lookup inside the
editor, while the vision allows network only for `kubelint self update`); an unbundled
`.vsix`; webpack (more configuration for the same single file); testing the source folder
only (the packaging step could drop a file); mocha 12, which VS Code 1.91 cannot load (it
needs Node 20.19 to `require` ES modules, and VS Code 1.91 runs Node 20.9).

### Configuration and suppressions

The file format, selector rules, flags, `exclude` patterns and suppressions are a public
contract, documented in [`user/configuration.md`](user/configuration.md) and
[`user/suppressions.md`](user/suppressions.md). Where the code
lives:

- `kubelint_config` finds and parses the file. Every value keeps its byte range, so
  errors are rendered as snippets of the file, with the same renderer as lint findings.
  It knows selectors only as strings.
- `kubelint_linter::RuleSelection::resolve` is the only place selectors are resolved,
  because that needs the rule registry. Configuration, flags and suppression comments
  all go through it. Its errors carry the list and index of the bad selector.
- `kubelint_settings::load` merges the file with the flags and remembers which list
  came from the file, so an error points back at the file only when the selector was
  written there. Its `SettingsError` carries the message, the configuration file and
  the range, and the caller renders it: the CLI prints a snippet, the language server
  will publish a diagnostic on `kubelint.toml`.
- `kubelint_linter`'s `suppression` module reads the suppression comments and the
  `kubelint/ignore` annotations of each file. The engine drops the findings they cover,
  per-object and cross-object alike, before sorting.
- `kubelint_settings::Exclude` normalizes paths lexically (no symlink resolution)
  before matching. Excluded directories are still walked and their files filtered
  afterwards.

### File discovery

`crates/kubelint/src/discover.rs` searches each directory named on the command line with
the `ignore` crate: `.gitignore`, `.ignore`, `.git/info/exclude`, the global git excludes
(also outside a git repository) and hidden-file skipping apply, and so do the ignore files
in parent directories. If that search finds no YAML file and the parent rules would ignore
a YAML file placed directly in the directory (`gen/*`, `gen/**`, `/gen/*`, a root
`*.yaml`), it is searched again without the parent rules: the `.gitignore` and `.ignore`
files above it and the repository's `.git/info/exclude`. The ignore files inside the
directory, the global git excludes, hidden-file skipping, `[files] exclude` and Helm
chart skipping still apply. The test is a probe path in the directory matched against the
parent ignore files, so a directory whose only YAML sits under an ignored subdirectory
(`node_modules/` above `app/node_modules/pkg/x.yaml`) is not searched again. A directory
with at least one visible YAML file is searched once with every rule, so hidden files
next to visible ones stay skipped.

**Why:** a root `.gitignore` with `gen/*` hides `gen/a.yaml`, yet `kubelint check gen`
after `helm template > gen/all.yaml` is a request to lint that directory. Without the
exception it checked 0 files and exited 0, so a CI step could pass while checking
nothing. The probe keeps the other parent rules working: `kubelint check .` inside a
subdirectory still skips the `node_modules/` the repository root ignores, and a root
`*.tmp.yaml` still hides one file among others. The probe reads the parent files itself
because the `ignore` crate offers no way to ask whether its parent rules hide a path.

**Rejected:**

- Never applying parent ignore files. `kubelint check .` inside a subdirectory would lint
  a `node_modules/` that the root ignores.
- Searching again whenever the first search finds nothing. A directory whose only YAML is
  under an ignored subdirectory would then lint that subdirectory.
- An error when a named directory yields no file. It fails CI for a legitimately empty
  directory and still lints nothing.
- Keeping the behavior. A CI step can pass while checking nothing.
- Keeping `.git/info/exclude` in the second search. The `ignore` crate loads it together
  with the parent ignore files, so it cannot be separated from them.

### Output formats

| `--format` | For | Notes |
| --- | --- | --- |
| `human` (default) | terminals | rustc-style snippets via `annotate-snippets`, colors when stdout is a TTY, summary line with timing. |
| `json` | scripts | Stable, versioned schema. Breaking it is a breaking change. |
| `sarif` | GitHub code scanning and other security dashboards | SARIF 2.1.0, hand-written `serde` structs (no SARIF crate dependency). |
| `github` | GitHub Actions logs | `::error file=...,line=...,col=...::message` workflow commands. |

The exact contracts are in [`user/output-formats.md`](user/output-formats.md).
`kubelint_output` cannot see the rule registry, so the CLI passes rule metadata in (for
example `SarifRule` for the SARIF rule list).

### Schema validation

M4 checks every built-in object against the real Kubernetes API schema of one chosen
Kubernetes version. Four decisions shape it.

**Source: the OpenAPI v3 documents of `kubernetes/kubernetes`.** They live in
`api/openapi-spec/v3/` at each release tag: one JSON file per group version, plus
discovery and non-resource documents (about 64 files and 12 MB in all). They are what
the API server itself serves. A root definition names its kinds in
`x-kubernetes-group-version-kind`, fields mark `required`, a referenced type is a
single-element `allOf` around a `$ref` (with or without a `default`), and a field that
takes a number or a string (`IntOrString`, `Quantity`) is a `oneOf`. The importer skips
the files that define no kind. The published documents carry no `enum`: allowed values
appear only in descriptions ("One of Always, Never, IfNotPresent"), so KL1106 reads a
hand-written table, like the API version lifecycle table of KL1104.

**Why:** the schema comes from the project that defines the API, at an exact tag, so a
finding can always be traced to upstream.

**Rejected:** the single OpenAPI v2 `swagger.json` (one 4.4 MB file, with no `default`
and no `oneOf`, so `IntOrString` reads as a plain string); third-party JSON Schema
collections such as `kubernetes-json-schema` (derived, sometimes late, and their
conversion loses details); the `k8s-openapi` crate (typed structs, not schema data, see
[Kubernetes object views](#kubernetes-object-views-not-typed-structs)); parsing the
allowed values out of descriptions (prose, with no fixed shape).

**Version window: the latest 4 minor releases.** On 2026-12-25 that is 1.35 to 1.38,
and the default is the newest. Each version is imported from its latest patch tag at
import time, because patch releases do not change the API: a new minor release is a
PR that imports it, drops the oldest and moves the default. `--kubernetes-version` and
the `kubernetes-version` config key take `1.37` or `v1.37`; a patch number (`1.37.2`)
is accepted and ignored. A version outside the window is an error that lists the
supported ones.

**Why:** upstream supports the latest 3 minor releases, and managed clusters often run
one more. Four versions cover nearly every cluster still getting updates while keeping
the binary small.

**Rejected:** only the latest version (a team one release behind would get findings
for fields it cannot use yet); every version since 1.16 (a much larger binary for
clusters that no longer get security fixes).

**Storage: a compact form generated by `cargo xtask import-schemas`, committed and
embedded in the binary.** The importer reads the files of one version from a local
directory (a sparse checkout of the release tag, see
[Importing a version](#importing-a-version)). It merges them
into one table of definitions keyed by definition name, since every file repeats the
shared ones (`ObjectMeta`), and builds a lookup from each group version kind to its
definition (a definition such as `DeleteOptions` lists several). It keeps only what
validation uses (types, properties, required fields, `additionalProperties`, array
items, `oneOf` and `$ref`, the `byte` and `date-time` formats of a string and the
`int32` format of an integer), drops descriptions, the other formats, defaults and the
list, map and patch extensions, and writes
`crates/kubelint_schema/schemas/<version>.json` with sorted keys, one definition per
line. `schemas/sources.toml` records the tag and commit
of each version. `kubelint_schema` embeds the files with `include_str!` and parses only
the selected version, once, on first use. The format version is a constant in
`kubelint_schema`, written into each file's header, and a test fails when a committed
file has an older one. `xtask` depends on `kubelint_schema` for it.

**Why:** about 12 MB per version is too much to vendor in Git for 4 versions and every
future release, while the stripped form is a fraction of that and its diffs show what
changed in the API between versions. JSON reuses `serde_json`, which the workspace
already has. Parsing one version takes 3 to 5 ms against the
[performance budget](#performance-budget), and the four versions 1.34 to 1.37 (1.1 MB
of JSON) grow the release binary from 3.4 MB to 4.6 MB once the CLI calls
`Schema::embedded` (both measured on Linux x86-64). Without the upstream files in
Git, CI cannot regenerate the output, so the test checks the format version, which
catches an importer change that was not followed by a new import.

**Why the three formats:** the API server decodes a `byte` string as base64 (Secret
`data`, `caBundle`), and kubectl and the server decode a `date-time` string as an RFC
3339 time (`creationTimestamp`), so text that is a fine string can still be rejected or
stored as other bytes. A rule that writes a string, such as KL1102's quote fix, must
know them. `Scalar::Bytes` and `Scalar::DateTime` keep them. The validator accepts any
string for `DateTime`, and for `Bytes` only one `is_base64` accepts (see the validator's
rules below). The server decodes an `int32` integer into 32 bits and rejects the
whole object for a number outside them (`replicas: 3000000000` gets `json: cannot
unmarshal number 3000000000 into Go struct field DeploymentSpec.spec.replicas of type
int32`), so `Scalar::Int32` keeps it and the validator accepts only an integer or a
whole float from `-2147483648` to `2147483647` there. An `IntOrString` holds its
integer in 32 bits too, although its `oneOf` branch has no format, so the importer gives
the integer branch of a schema with `format: int-or-string` the `int32` format
(`targetPort: 3000000000` is rejected the same way). A kept format next to `$ref` or
`allOf`, or on a value of another type (`int32` on anything but an integer, the others
on anything but a string), stops the import or the load.

**Rejected:** vendoring the upstream files so CI can regenerate the output (repository
size); keeping every `format` (`int64` is the range `Scalar::Integer` already checks,
and `double` changes nothing the validator reads); keeping `format` as a free string on
every shape (each caller would compare strings); generated Rust tables (slow builds and
huge source files); a binary format such as `postcard` or compression such as `zstd`
(new dependencies and unreadable diffs, worth revisiting only if the binary grows too
much); a SHA-256 of each upstream file in `sources.toml` (a hash crate for a check that
cannot run offline, while the tag and commit already pin the input); downloading
schemas at run time (kubelint never uses the network).

#### Importing a version

```bash
git clone --depth 1 --branch v1.37.2 --filter=blob:none --sparse \
  https://github.com/kubernetes/kubernetes /tmp/kubernetes
git -C /tmp/kubernetes sparse-checkout set api/openapi-spec/v3
cargo xtask import-schemas /tmp/kubernetes
```

The importer reads the tag and commit from the checkout with `git`, takes the minor
version from the tag (`v1.37.2` gives `1.37`, a pre-release tag is refused), refuses a
checkout whose `api/openapi-spec/v3` differs from the tag, and replaces that version's
file and its `sources.toml` entry. A document that lists no
`x-kubernetes-group-version-kind` (`version_openapi.json`, `logs_openapi.json` and the
OpenID documents) is skipped without checking its keywords, and an input where no
document lists one is an error. A definition repeated across files must have the same
stripped form in each (only its `x-kubernetes-group-version-kind` list differs), and a
group version kind must belong to one definition. A keyword the importer does not know
(`enum`, `anyOf`, `x-kubernetes-preserve-unknown-fields`) stops the import with the
definition and the keyword, and so does a `$ref` or an `allOf` next to a keyword the
importer keeps (`kubelint_schema` reads only the reference) and an output that
`kubelint_schema` cannot load.

**Why:** a new upstream keyword can change what a field accepts, so dropping it unseen
would make the validator wrong without a trace. Reading the version from a clean
checkout of the tag means a file is never labeled with another version than the one it
came from.

**Rejected:** dropping every unknown keyword (silent drift); passing the version and
commit as arguments (they can disagree with the checkout).

`kubelint_schema` lists the embedded versions once, in the `embed!` call of
`src/embedded.rs`. Because `xtask` builds `kubelint_schema`, a listed file must exist
before the importer can run: import a new version first, then add it to `embed!`, and
remove a dropped version from `embed!` before deleting its file and its `sources.toml`
entry.

After importing a new version, run the discovery of
[object scope](#kubernetes-object-views-not-typed-structs) on a server of that version
and add any new cluster-scoped kind to `cluster_scoped_group`
(`crates/kubelint_k8s/src/gvk.rs`). Probe the names of its new kinds the same way
([name syntax](#kubernetes-object-views-not-typed-structs)) and list the ones with a
DNS subdomain or path segment rule in `name_syntax`. To find the new kinds, compare the
group and kind of each resource kind of the new schema file with the previous one,
leaving out lists and the `io.k8s.apimachinery` meta kinds and ignoring the version.

**Why:** the list stays visible in code and the crate needs no build script.

**Rejected:** a `build.rs` that generates the list from `schemas/` or `sources.toml`
(one more build step, for a list that changes once per Kubernetes release).

**Validator: our own, span-aware, in `kubelint_schema`.** It walks the `kubelint_yaml`
tree of an object against the definition of its group version kind and reports each
problem with the `TextRange` of the offending key or value. Its rules:

- `$ref` and the single-element `allOf` around it are followed. A `oneOf` accepts a
  value that matches any branch.
- An object with `properties` and no `additionalProperties` is closed: another key is
  an unknown field. An object with `additionalProperties` is a map of that schema. An
  object with neither (`RawExtension`, the `JSON` of a CRD) accepts anything.
- An explicit null (`key:`, `~`) is accepted for every field that is not required, as
  the API server treats it as unset. A required field that is null or missing is a
  missing required field. A null list item is the exception: the server decodes it as
  an empty object, so `ports: [~]` lacks `containerPort`.
- A required field written as an empty string or list of its own type (`name: ""`,
  `containers: []`, `Node::is_kubernetes_empty`) is also a `MissingField`, with the
  value in `empty`. The API server's validation reads such a value like a missing one
  for some fields and accepts it for others, as for missing fields, so a consumer
  decides. An empty value of the wrong type (`selector: ""`) is a `WrongType` only.
- Scalars are typed with `Node::resolve_kubernetes`, the YAML 1.1 rules `kubectl` uses,
  so the validator agrees with what would be sent. An integer field also takes an
  integral float such as `1.0` or `1e2`, which `kubectl` sends as a JSON integer, as
  long as it fits the field's 32 or 64 bits. A number field takes any finite number,
  and a string or boolean field only its own type.
- An object whose group version kind is not in the selected version is skipped without
  a finding. That covers custom resources, removed versions (KL1104 reports those) and
  group versions added after the selected version.
- An alpha or beta group version that the selected version's OpenAPI documents list is
  checked like any other, although a default API server does not serve it (the 1.35
  schema has `certificates.k8s.io/v1alpha1` `ClusterTrustBundle`).
- Of a key written twice in a mapping, only the last value is checked, as only that one
  reaches the server.
- `Schema::validate` returns typed problems (`UnknownField`, `WrongType`,
  `MissingField`, `UnsupportedValue`), each with the node it points at and its field path as the API server
  writes it, with map keys in brackets
  (`spec.template.spec.containers[0].resources.limits[cpu]`). It walks the tree with its
  own stack, so a document nested 10,000 levels deep does not overflow the call stack.
- A string in a `byte` field that the server cannot decode as base64 is an
  `InvalidBase64` problem. `kubelint_k8s::is_base64` follows Go's `base64.StdEncoding`,
  which the server's JSON decoder uses: the standard alphabet in groups of four with `=`
  padding, skipping `\r` and `\n`, and accepting nonzero bits after the last
  character (`aGVsbB==`). KL1107 reports it.
  **Why:** the server rejects the whole object with `illegal base64 data at input byte
  N`, which names no field, while the schema already says which fields hold base64.
  **Rejected:** reporting it as a KL1102 wrong type (the value is a string, the type is
  right, and its help would be wrong); a base64 crate (a check of a few lines, and a
  strict decoder would refuse the trailing bits the server accepts).
- `MissingField` follows the OpenAPI `required` lists, which the server does not enforce
  by themselves: its validation code decides. A required boolean that is missing decodes
  as `false` and passes (`served` of a CRD version), while a missing `containerPort` is
  rejected. KL1103 chooses which of these problems to report.

**Why:** the findings need exact positions and plain words, which a generic validator
cannot give.

**Rejected:** a JSON Schema crate such as `jsonschema` (it validates a
`serde_json::Value`, which has no positions, its messages are generic, and Kubernetes
OpenAPI is not plain JSON Schema).

**Why alpha and beta versions are checked:** a cluster that enables such a group
version validates its objects against the same schema, so a finding there is right
wherever the object can be applied at all. Whether the group version is served is a
different question, for a rule of its own.

**Rejected:** skipping alpha and beta group versions (an unknown field in an object
that a cluster serving the version rejects goes unreported); a list of default-served
group versions per Kubernetes version (it is not in the OpenAPI documents and would be
maintained by hand for every release).

The schema rules KL1101 to KL1103, KL1106 and KL1107 are rules like any other: the
validator returns typed problems (unknown field, wrong type, missing required field,
unsupported value, invalid base64) and each rule turns its kind into a diagnostic. A
rule reads them from `ObjectContext::schema_problems`, which validates the object
against the selected version once, on the first rule that asks, and keeps the problems for the other rules.
No rule calls `Schema::validate` for the selected version itself. KL1101 validates
against the latest version only when it finds an unknown field under an older
`--kubernetes-version`.

**Why:** the five rules read the same walk, and each walk costs about as much as all
the other rules together (see [Measuring it](#measuring-it)). Sharing it keeps the
output byte for byte the same.

**Rejected:** linting the objects of one file in parallel (it helps only the one file
case, and the parse, half of that time, stays on one thread); one schema rule that
reports four codes (a rule has one code, and selection works per rule); validating
every object before the rules run (a run with no schema rule enabled would pay for it).

KL1102 never reports a scalar that KL1007, KL1009 or KL1010 checks, whether or not those
rules are enabled, so one rule's output never depends on another rule's configuration.
Those rules report such a scalar with a message about its own field, and a mapping or
list there is left to KL1102. User-provided CRD schemas come after M4, through the same
validator.

**Rejected:** reporting such a scalar in both rules (two findings with the same fix);
skipping it in KL1102 only while the other rule is enabled (the output of one rule
would depend on the configuration of another).

KL1106 reads the allowed values of a field from `ALLOWED_VALUES` in
`kubelint_schema/src/enums.rs`, keyed by definition and field like the KL1103 list, and
the validator reports a string outside them as an `UnsupportedValue` problem. It looks
the definition up only for a field whose name is in the table. A value of another type
stays a `WrongType` problem for KL1102, and a null is never reported. Each row also
records what the server does with an empty string: `Empty::Defaulted` when it accepts
`""` (defaulting replaces it, as for `imagePullPolicy`, or the field may stay unset),
`Empty::Rejected` when it validates `""` like any other value (`mountPropagation`,
`internalTrafficPolicy`, `ipFamilyPolicy`, an EndpointSlice port's `protocol`). Each
field has a
reported fixture case that the end to end check sends to the server, which answers
`Unsupported value`. The table holds one set per field. The one field whose values
depend on where it is, a pod template's `restartPolicy`, is checked by KL1106 itself:
`TEMPLATE_RESTART_POLICIES` in `invalid_enum_value.rs` lists the kinds whose template
accepts fewer values than a pod (only `Always` in a workload, `OnFailure` or `Never` in
a Job or CronJob), and the rule finds the template through `Object::pod_spec`. An
`UnsupportedValue` problem on that same value is reported by that check instead, so
the help lists only the values the template accepts. A container's `restartPolicy`,
which only 1.35 and later validate, is checked by KL1106 itself for the same reason.

**Why** the empty string flag: these fields are pointers or have no default, so a
written `""` reaches validation and the server answers `Unsupported value: ""`, while
the server fills in `""` for the others. Each row's choice was run against a v1.37.4
server.

**Rejected:** skipping `""` everywhere (misses objects the server rejects); reporting
`""` everywhere (false positives on `imagePullPolicy: ""` and the other defaulted
fields).

**Why:** the published OpenAPI documents carry no `enum`, so the values have to be
written down. Checking them in the validator walk reuses its field paths and its
handling of aliases, merge keys and repeated keys, so one row covers a field wherever
its definition appears.

**Rejected:** reading the values out of the field descriptions (prose, see the schema
source above); a rule that finds each field through the `kubelint_k8s` views (a
separate walk per field, which misses a definition reached from a kind the views do not
know).

**Why:** the template restriction is by kind, not by definition, since every template
holds the same `PodSpec`, and `pod_spec` already knows where each kind keeps its
template and which API groups serve it.

**Rejected:** rows keyed by kind in `ALLOWED_VALUES` (the validator walks definitions
and does not know which object a `PodSpec` belongs to); a second set of template paths
in the rule (a copy of the `kubelint_k8s` workload table that could drift from it).

KL1104 reads `REMOVED` in `kubelint_schema/src/lifecycle.rs`: each `apiVersion` and
kind that the [Kubernetes deprecation guide](https://kubernetes.io/docs/reference/using-api/deprecation-guide/)
lists as removed, the minor version that removed it, the `apiVersion` that replaces it
(none for PodSecurityPolicy) and whether the guide lists notable field changes for it. It compares `apiVersion` and `kind` as written and
reports the `apiVersion` value when the selected version is at or after the removal. A
test checks the table against every embedded schema: a removed kind is absent from each
version at or after its removal, and its replacement is present.

**Why:** a removed version is absent from the OpenAPI documents of the versions that no
longer serve it, so the schema cannot say it was ever there, nor what replaced it. The
deprecation guide is the upstream list of most of what a default API server stopped
serving, with the replacement and the fields that changed (it leaves out a few, see the
KL1104 known gap in the roadmap). The test keeps a hand-written row from
contradicting the schemas kubelint ships.

**Rejected:** deriving removals by comparing the embedded schemas (the window starts at
1.35, while every removal of the guide happened by 1.32, so it would find none of them);
reporting every group version kind that the selected schema lacks (custom resources look
the same); a link to the guide in each help line (no other help carries a URL, and
`kubelint rule KL1104` links it).

KL1104 also reads `PRERELEASE_REMOVED`: each alpha or beta `apiVersion` and kind that an
embedded schema has and the next one lacks, with the minor version that dropped it, and
the rows removed by the first version of the window, kept from earlier windows. The
guide does not list them, because no default API server served them. The replacement is
not written down: the lookup takes the most stable version of the same group that the
selected schema has for the kind and does not deprecate (stable before beta before
alpha, then the highest numbers, as Kubernetes orders versions), so
`scheduling.k8s.io/v1alpha1` `Workload` becomes `v1alpha2` on 1.36 and `v1beta1` on
1.37. `fields_changed` compares the removed definition, in the last embedded schema that
has it, with the replacement's: it is true when the replacement lacks a field, gives one
another type or requires one the removed version did not. A row removed by the first
version of the window has no embedded schema left to compare, so its `fields_changed` is
true.

**Why:** a finding that says to check the fields when they did not change costs a look
at the rule page; one that says nothing when they did leaves the user with unknown
fields to find.

**Rejected:** keeping the schema of the version that left the window (a quarter more
embedded JSON for three rows); a written `fields_changed` per row (the replacement, and
so the answer, changes from one release to the next).

A test derives the removed kinds from every pair of consecutive embedded schemas,
leaving out lists and the `io.k8s.apimachinery` meta kinds (`DeleteOptions`,
`WatchEvent`), and checks that the table equals them, so importing a new version fails
until its removals are listed.

**Why:** these versions are in the OpenAPI documents up to the release that drops them,
so the schemas give both the removal and the replacement. The table keeps a lookup from
parsing the older schemas for every object they lack, which every custom resource is;
only an object that matches a row reads them. The replacement changes from one release
to the next (an alpha version is often followed by another alpha, then a beta), so a
written one would be wrong for part of the window.

**Rejected:** finding removals at lint time by comparing the embedded schemas (parses up
to three schemas for each custom resource); a written replacement per row (several per
row, one for each release); copying the guide's notable changes (it has none for these
versions); counting a field that only the replacement adds as a change (an object
written for the removed version still fits).

KL1105 reads `DEPRECATED` in the same file: each `apiVersion` and kind that a default
API server of the window accepts with a deprecation warning, the minor version that
deprecated it and the `apiVersion` and kind to use instead. Today that is `v1`
`Endpoints` (1.33, replaced by `discovery.k8s.io/v1` `EndpointSlice`). The finding
points at `kind`, because the kind is deprecated and `v1` is not. A test checks that each
listed kind and its replacement are in every schema of the window that deprecates it,
and that no listed kind is also removed.

**Why:** a default server of the window warns about no other kind it serves, which a
`kubectl get` on every served resource of 1.34, 1.35, 1.36, 1.37 and 1.38 shows, and it
serves no alpha or beta version. The end to end check judges each case by that warning.

**Rejected:** `v1` `ComponentStatus`, which the server also warns about but refuses to
create (`MethodNotAllowed`), so no manifest holds one.

KL1105 also reads `PRERELEASE_DEPRECATED`: each alpha or beta `apiVersion` and kind that a
release of the window has in its schema and deprecates, with the minor version that its
`APILifecycleDeprecated` method, in the `zz_generated.prerelease-lifecycle.go` files of
`staging/src/k8s.io/api`, returns. Kinds deprecated only after 1.38
(`scheduling.k8s.io/v1beta1` `Workload` in 1.40) are left out until a release of the
window reaches their minor. A
server warns about such a kind once its version reaches that minor, while it still
serves it, so the rule reports it only when the selected schema has the kind. The
replacement is the most stable version of the same group, more stable than the
deprecated one and not deprecated itself, that the selected schema has for the kind, and
`fields_changed` compares the two definitions in that schema. KL1104 picks its
replacements the same way. When there is none (`coordination.k8s.io/v1alpha2` and
`v1beta1` `LeaseCandidate` on 1.37), the finding stays and its help says so. These findings point at `apiVersion`, as the version is deprecated and the kind
is not. The table was read from the four release tags of the window and holds the minor
of the newest one. For `certificates.k8s.io/v1beta1` `ClusterTrustBundle` and
`PodCertificateRequest` and `storagemigration.k8s.io/v1beta1` `StorageVersionMigration`
the older tags returned a later minor, so no older release of the window warns earlier.

**Why:** the server warns about these versions like about `Endpoints`
(`resource.k8s.io/v1beta1 DeviceClass is deprecated in v1.35+, unavailable in v1.38+`),
and the end to end server, which enables every API version, judges each case by that
warning. A cluster that enabled a beta version gets the warning on every write, so the
rule tells the user before they apply.

**Rejected:** dropping a finding without a more stable version to move to (the server
warns about it all the same, and the end to end check would disagree); the
`APILifecycleRemoved` minor in the help (it is a plan, not what happened:
`storagemigration.k8s.io/v1alpha1` says 1.36, but 1.35 already dropped it); deriving the
table from the schemas (the OpenAPI documents carry no deprecation).

KL1103 reports a `MissingField` problem only when the definition that requires the
field and the field are on its hand-written list (`REJECTED_WHEN_MISSING` in
`missing_required_field.rs`), and every row has a fixture case that the end to end
check sends to the API server. `MissingField` names that definition
(`io.k8s.api.core.v1.Container`), so a row matches one type wherever it appears: in a
Pod, a workload template or a CronJob. The finding points at the field's key when it is
written with a null value, at the value when it is empty (`name: ""`), else at the
first key of the mapping that lacks it. An empty value that an alias or a merge key
brings in, or that has no text, is reported at the key like a missing one, so the
finding stays on the object's own lines.

**Why:** the OpenAPI `required` lists are not what the server enforces. A v1.37.3
server accepts a CRD version without `served` (it decodes as `false`) and a RoleBinding
`roleRef` without `apiGroup`, so reporting every listed field would give false
positives, which the vision ranks worse than no rule. A field added to the list only
with a case the server rejects cannot be wrong without the end to end job failing.

**Rejected:** reporting every field of the `required` lists (false positives such as
`served`); a list of field paths per kind (`spec.template.spec.containers[].name`
written out for every workload and the CronJob, where one definition row covers them
all); pointing at the whole mapping (a finding on a `spec` mapping would highlight the
rest of the object).

An empty required value is reported by the same rows, with the message "has an empty"
instead of "has no", because the server answers `name: ""` and a missing `name` with
the same `Required value`.

**Why:** an empty value is where the server's Go types meet YAML: `""` and `[]` decode
to the zero value that the validation code checks, exactly as an absent field does. The
rows already list the fields the server rejects that way, and the end to end check
proves each case.

**Rejected:** a separate `ProblemKind` variant (every consumer would match two variants
for one condition, and the definition and path are the same); checking empty values
inside the rule only (the rule cannot tell which definition holds a value without
walking the schema again); counting a zero number as empty (`containerPort: 0` is
rejected, but `replicas: 0` and many other zeros are valid, so it needs its own
evidence).

No schema requires `spec`, and the validator never visits an object that is absent or
null, so a missing or null `spec` gives no `MissingField` problem at all. KL1103 checks
it itself for the built-in kinds on a second list (`REQUIRED_BEYOND_SCHEMA`): the kinds
that a 1.34 and a 1.37 server reject without `spec`, each with a fixture case. The same
list holds the other fields the server requires and no schema does, each as a path
checked only when every mapping on it is written: the pod `template` of a ReplicaSet,
ReplicationController or PodTemplate, every pod template's `spec`, a CronJob's
`jobTemplate.spec` and an autoscaler's `scaleTargetRef.apiVersion`. A Service's `ports`
is checked by code, as the server skips it for a headless or `ExternalName` Service. A ConfigMap,
PodDisruptionBudget, NetworkPolicy or ResourceQuota without `spec` is accepted, and has
a "Not reported" case. The finding points at the `spec` key when it is null, else at
the first key of the object, like the others.

**Why:** the server answers a missing `spec` with the fields inside it
(`spec.containers: Required value` for a Pod), which reach the user one `kubectl apply`
at a time. One finding on `spec` says what is wrong in one place.

**Rejected:** reporting each field the `spec` would need (several findings for one
mistake, and a row per kind for fields the `spec` rows already cover); giving the
validator a `required` for `spec` (the schema importer would then add a field Kubernetes
does not mark, for every version).

### Self update

`kubelint self update` runs the latest release's installer again, the way a user
installs:

1. Read the receipt the installer wrote
   ([what the installer writes](user/getting-started.md#what-the-installer-writes)).
   Stop unless the running binary is in the folder it names.
2. Read the latest version from `dist-manifest.json`, which every release carries, at
   `releases/latest/download/`.
3. When that version is newer, run its installer with `KUBELINT_INSTALL_DIR` set to the
   receipt's folder and `KUBELINT_NO_MODIFY_PATH=1`. The installer replaces the binary
   and rewrites the receipt, and leaves the shell profiles and the `PATH` as the first
   install set them up, even if the user changed them since.

Downloads use `curl`, or `wget` when `curl` is missing (Windows 10 and 11 include `curl`).
On Windows the installer runs from the downloaded file with `powershell -File`. Windows
cannot replace a running exe but can rename it, so `kubelint.exe` is renamed to
`kubelint.previous.exe` and a copy takes its place until the installer overwrites it. A
failed install renames it back, and a hidden PowerShell deletes it after kubelint exits.

**Why:** no new dependency. The binary grows by about 160 KB (the JSON parser) and the
build time does not change.

**Rejected:**

- The `axoupdater` crate, which does the same steps in process. It adds about 110 crates
  (an HTTP and TLS stack and `tokio`), more than doubles the binary (3.4 MB to 7.6 MB on
  Windows, to about 8.5 MB on Linux) and the release build time. Version 0.10.3 also
  fails on Windows when the temp folder path has a space, leaves no `kubelint.exe` when
  the update is interrupted, and adds the `PATH` setup back when the user removed it.
- dist's `install-updater`, which ships a separate `kubelint-update` binary instead of a
  `kubelint self` command.
- Running the Windows installer the way the install command does,
  `powershell -c "irm <url> | iex"`. Microsoft Defender's machine learning can flag that
  command shape as `Trojan:Win32/Commando`, and blocked it on 2026-11-17.

## Testing

How tests are written is in [`conventions.md`](conventions.md#tests).

- **Unit tests** live in their own files: `crates/<crate>/tests/`, or `<module>/tests.rs`
  when they need private items ([conventions](conventions.md#tests)).
- **Rule tests** are snapshot tests: a fixture YAML file per rule in
  `crates/kubelint_linter/resources/test/fixtures/<category>/<CODE>.yaml` containing both
  violating and passing cases, linted with only that rule enabled, rendered as text and
  compared with `insta`. One loop in `crates/kubelint_linter/src/rules/tests.rs` covers
  every rule of the registry, with one snapshot per rule code.
- **CLI tests** in `crates/kubelint/tests/` run the real binary (`assert_cmd`) and
  snapshot stdout, stderr and the exit code.
- Snapshots are reviewed like code. Update with `INSTA_UPDATE=always cargo test`, then
  read the diff.

### End to end checks

A rule is right only if Kubernetes agrees with it. `.github/scripts/e2e-apiserver.sh
[VERSION]` starts a real API server (etcd and `kube-apiserver`, any version, downloaded
when missing) and the Docker daemon, and prints the `KUBECONFIG` and `PATH` to use. One
server runs per checkout: a second call for the same version reuses it, a call for
another version replaces it. Each server takes the first free ports from 2379 (etcd)
and 6443 (API) and its own token, so the servers of several checkouts run side by side.
Starts on one machine run one at a time, so two never pick the same ports. Then:

- `kubectl apply --dry-run=server -f <file>` gives the API server's verdict on an
  object: decoding, validation and admission, including Pod Security once the namespace
  has a `pod-security.kubernetes.io/enforce` label. A dry run creates nothing, so create
  the namespaces a file uses first with `kubectl create namespace`.
- `docker run` with the flags that match a pod's `securityContext` shows whether an
  example container starts: `--user`, `--read-only`, `--cap-add`, `--cap-drop`,
  `--privileged`, `--security-opt no-new-privileges` for
  `allowPrivilegeEscalation: false`, and `--tmpfs <path>:exec` for an `emptyDir`. Docker
  applies its own seccomp profile, so add `--security-opt seccomp=unconfined` unless the
  pod sets `seccompProfile: RuntimeDefault`.

The server runs with `--allow-privileged=true`, as real clusters do, and without the
`ServiceAccount` admission plugin, because no controller creates service accounts. It
reports only the first decoding error of an object, so one bad value can hide another.

**Why:** the routine's VM has Docker but withholds the permission a kubelet needs to
start pods (lowering a process's OOM score), so a full cluster cannot run there. The
claims rules make are about what the API server accepts, which the bare server answers
exactly and starts in about 4 seconds for any version of the window, or about what a
container does with a given `securityContext`, which `docker run` shows. Kubelet
behavior (probes, the `runAsNonRoot` check, evictions) is not covered and is checked
against the kubelet source instead.

**Rejected:** `kind` or `k3s` in the VM (pod sandboxes fail with "failed to update
/proc/self/oom_score_adj: Permission denied", tested on 2026-11-15); a managed cluster
(an account and a secret, and network calls from CI to a shared cluster).

The server also runs with `--runtime-config api/all=true`, which enables every alpha and
beta API version. A version is then served unless Kubernetes registers its storage only
behind a feature gate that is off by default: `storagemigration.k8s.io/v1beta1` on 1.35
and 1.36, and `scheduling.k8s.io/v1alpha1` on 1.35 still answer `no matches`, while
alpha versions whose storage checks no gate (`coordination.k8s.io/v1alpha2`,
`resource.k8s.io/v1alpha3`) are served. A case about a hidden version carries an
`# e2e-skip <version>` line.

**Why:** a default server serves no alpha or beta version on 1.34 to 1.37, so it gives
the same `no matches` answer for a version a release removed and for one it only turned
off. KL1104 could not show on 1.34 to 1.36 that it is right to pass
`networking.k8s.io/v1beta1` `ServiceCIDR`, and the alpha and beta deprecations of KL1105
show their warning only on a server that serves them. With the flag the whole fixture
check gives the same verdicts on 1.34 to 1.37 as before.

**Rejected:** also passing `--feature-gates AllAlpha=true,AllBeta=true` (on 1.34 and 1.35
it makes the server accept Service names that start with a digit, which a default server
of those versions rejects and KL1008 reports); a second server with every API for the
rules that need it (twice the servers in each CI job for the same answers).

#### The fixture check

`cargo xtask e2e [<CODE>...]` checks rule fixtures against the API server that
`e2e-apiserver.sh` started, at the server's own version. It labels namespaces, so it
refuses to run with any other `KUBECONFIG`. The CI job `e2e` runs it through
`.github/scripts/e2e.sh` on every version kubelint has a schema for, and any
disagreement fails CI.

- It splits a fixture at its `---` lines into cases, each with the comment above it, and
  lints the whole file with only that rule, at the server's version. A case is reported
  when a finding starts inside it or on the `---` line after it, where the parser
  reports a flow collection the case left open.
- It reads the fixture as `kubelint check` reads a file (`SourceFile::decode`), and
  sends each case as the fixture writes it, so a byte that does not decode reaches
  `kubectl` as written (KL0004).
- It creates every namespace the cases use and sends each case alone, with the check's
  `kubectl` command: `apply --dry-run=server` by default, and
  `create --dry-run=server` for KL1001, KL1002, KL1003 and KL1008, because
  `kubectl apply` refuses an object without a `name`, including one with only a
  `generateName`, before it sends it. KL1004 needs objects that stay: a dry run accepts both copies of a
  duplicate, so its cases are sent in order with a real `kubectl create`, and a copy
  gets `AlreadyExists` once an earlier case stored the object. Its cases are deleted
  before and after its check, with each namespace the deletion leaves `Terminating`
  finished through the `finalize` subresource (no namespace controller runs). Objects
  made from a `generateName` stay, since a file cannot name them and they never collide.
  A namespace whose name the server rejects is not created, so a case in it gets
  `NotFound`, which is the answer a cluster gives for it.
- Each checked rule (`CHECKS` in `crates/xtask/src/e2e.rs`) has the answers that mean
  its field is wrong (its needles) and the stage where the server gives them. A needle
  matches within one line, with list indices written `[]` and `*` for any text, so it
  names the field and not only the error (`containers[].name: Duplicate value`, not a
  duplicate volume name). A case agrees when the rule reports it exactly when the server
  gives one of them, except at the `Accepted` and `Parsed` stages, which have no
  needles: there a case agrees when the server accepts it, or when `kubectl` reads it as
  YAML.

  | Stage | Rules | The server judged the case when |
  | --- | --- | --- |
  | Parsing | KL0001 | always (`kubectl` reads the YAML, or the JSON of a case that starts with `{`, first, so any other answer shows it parsed the case) |
  | Parsed | KL0002, KL0003, KL0004 | always, and `kubectl` must read the case as YAML whether the rule reports it or not, because these rules are about text `kubectl` reads without a word |
  | Client | KL1001, KL1002, KL1016 | it accepted the case, gave a needle, or `kubectl` reported `error validating data` or `resource mapping not found` or the server a validation error (`kubectl` names every missing `apiVersion` and `kind`, then looks the kind up, before it sends an object). An empty or blank field is named by the mapping answer for it (`in version ""`, `no matches for kind "  "`), by `Object 'Kind' is missing` or, for a core kind with an empty `apiVersion`, by the server's `the server could not find the requested resource`, which a malformed `apiVersion` such as `apps/` gets too |
  | Decoding | KL1009, KL1101, KL1102, KL1107 | it accepted the case, gave a needle, or reported a validation error (decoding reports one error, and validation runs only after it passed) |
  | Validation | KL1003, KL1005, KL1006, KL1007, KL1008, KL1010, KL1012, KL1013, KL1014, KL1015, KL1103, KL1106 | it accepted the case, gave a needle, or reported validation errors other than `invalid label selector` (validation reports every invalid field, but an invalid workload selector skips the checks of the pod template) |
  | Warning | KL1011 | it accepted the case (a validation error comes without warnings) |
  | Storage | KL1004 | it accepted the case or gave a needle (the server looks for an existing object only after validation and admission passed) |
  | Accepted | KL2008, KL2009, KL3001 to KL3008 | always, and it must accept the case whether the rule reports it or not, because these rules give advice about objects the server takes |
  | Pod Security | KL2001 to KL2007, KL2010 to KL2022 | it accepted the case or named a Pod Security check, in namespaces that enforce the rule's level (`baseline` or `restricted`) |

  A Pod Security needle is a check name (`privileged`, `runAsNonRoot != true`...),
  given in a rejection for a Pod and in a warning for a workload. A case the server
  rejects before the rule's stage is a disagreement too, because it proves nothing.
- Custom resources in fixtures use the `example.com` group. Before it sends a rule's
  cases, the check creates a CustomResourceDefinition for each `example.com` kind that
  a case without a marker uses (an item of a `kind: List` included), with every version
  the cases give it, and waits until the server serves it. Each kind is namespaced and
  keeps every field, so the server checks only the `metadata` of such a case, as for
  any custom resource (its name as a DNS-1123 subdomain, its namespace, its labels and
  annotations). The definitions come from the cases of every checked rule at once, and
  a definition of the same name that an earlier run left is deleted first, since the
  server refuses an update that drops a version it stores. Two kinds that differ only
  in case would share a definition name, and stop the run. A definition also registers
  its group version as an APIService (`v1.example.com`), so the fixtures' own
  APIService and CustomResourceDefinition cases use `example.org` instead.
- A reported case that the rule's fixes change when it is linted alone is sent a second
  time after its fixes, and printed with `(fixed)`
  ([checking a fix end to end](#autofix)).
- A case the server cannot judge carries a marker comment with the reason:
  `# e2e-skip: <reason>` on every version, `# e2e-skip 1.35: <reason>` on one (a marker
  with no reason or an unsupported version stops the run). Typical
  reasons are schema problems, invalid names and fields that are
  rejected first, cases where `kubectl apply` and `kubectl create` disagree, and
  deliberate differences between the rule and the server. The
  run prints every skipped case with its reason.

**Why:** the fixtures already hold every case a rule decides, each with its intended
verdict, so checking them needs no second set of examples. Markers live in the fixture
next to the case they explain, so a new case is checked by default and leaving it out
takes a written reason. Judging by the rule's own answer, not by acceptance, keeps cases
testable that the server rejects for something else too: a `restricted` namespace flags
several checks at once, and most fixture workloads have no containers. `kubectl apply`
stays the default because it is what users run. A dry run of `kubectl create` is used
where `apply` sends nothing, and KL1004 needs a real `kubectl create` because `apply`
turns the second copy of an object into an update, which never gets `AlreadyExists`. The
rules of the `Accepted` stage are judged by acceptance alone, because the server has no
answer for their advice (a missing memory limit or an unpinned tag): what the check can
show is that their fixtures, reported or not, are objects the server takes. The syntax
rules other than KL0001 are judged by parsing alone for the same reason: a duplicate key
or a bad suppression is text `kubectl` reads without a word, and most of their cases are
fragments that the server would reject for other fields.

**Rejected:** a separate set of end to end examples (it drifts from the fixtures); a
list of skipped cases outside the fixtures (line numbers move with every edit); running
only the newest version (Pod Security changed between 1.36 and 1.37, and KL1008 knows
version dependent names); `kubectl create` for every rule (it keeps the null labels that
`apply` drops, so KL1005 cases would change verdict); for KL1004, one dry run of each
duplicate pair (the server accepts both) and a delete after every case (a duplicate in a
later case would never meet its first copy); skipping the KL1003 and KL1008 cases
without a `name` (every case KL1003 reports, and every KL1008 case with a `generateName`
and no `name`); for the `Accepted` stage, needles of their own (the server says nothing
about the advice) and splitting every case it rejects into a valid part and an invalid
one now (a known gap in the roadmap, too large for this check); for KL0002 and KL0003,
acceptance by the server (19 of their 32 cases are fragments it rejects for other
fields, which would need markers that say nothing about the rules); for KL0001, the
`Client` stage, which reads the server's answer to a case `kubectl` did not parse, and a
marker on each case whose error the parser finds at the next `---` (the finding is the
rule's answer for that case, so it belongs to it).

The CustomResourceDefinitions come from the cases themselves.

**Why:** most rules have a "Not reported" case for a custom resource that looks like a
built-in kind, and without a definition `kubectl` cannot map the kind (`no matches for
kind`) and never sends the object, so 44 such cases carried `# e2e-skip`. Defined, they show
that the server accepts what the rules pass, and that it rejects what KL1003 and KL1008
report on a custom resource. Deriving the definitions from the cases means a new
`example.com` case is checked without a second file to edit. One group keeps the
definitions apart from a misspelled or removed group that a rule must leave unknown (the
KL1104 cases). KL1008 does not check custom resource names (`rules/README.md`), so its
case with such a name keeps a marker.

**Rejected:** a file of CustomResourceDefinitions next to the fixtures (it must list
every kind a case uses, by hand); defining every group the embedded schemas lack (a case
about an unknown group would then be accepted); a schema with the fields of the kind a
custom resource imitates (the rules under test pass those cases whatever the fields
hold, and the server checks nothing else of a custom resource without such a schema).

## Performance budget

- Lint 10,000 objects in under 1 second on a laptop, release build.
- No regex compilation per object (compile once, `std::sync::LazyLock`).
- No per-object allocation of the whole document. Views borrow from the tree.

### Measuring it

```bash
cargo xtask gen-corpus
cargo build --release
time ./target/release/kubelint check target/bench-corpus --format json > /dev/null
```

`cargo xtask gen-corpus [--objects <N>] [<DIR>]` writes a deterministic corpus of
exactly `N` objects (default 10,000) into `DIR` (default `target/bench-corpus`). Each
group of five files is one application in its own namespace (its DaemonSet runs in
`kube-system`), built from the templates
in `crates/xtask/resources/corpus/`: Deployments, a StatefulSet, a DaemonSet, a Job and
a CronJob with Services, ConfigMaps, a Secret, RBAC, an Ingress, a network policy and
an autoscaler. Some parts are clean and some have typical security and reliability
findings. The corpus has no syntax or correctness findings, which
`crates/xtask/tests/corpus.rs` checks on 160 objects, along with the exact object count.
Files hold at most four objects, so the corpus does not measure one large file.

Measured on 2026-11-16 (release build of `78b2116`, 4 cores, Linux cloud container,
five runs each, 10,000 objects in 3,125 files, 11,250 findings with the default rules):

| Output | Wall time |
| --- | --- |
| `--format json` | 0.14 to 0.15 s |
| `--format json`, one thread (`RAYON_NUM_THREADS=1`) | 0.29 to 0.34 s |
| `--format human` | 0.20 to 0.23 s |
| `--format json`, the same 10,000 objects in one file | 0.26 s |
| `--format human`, the same 10,000 objects in one file | 60 s |
| `--format json`, 20,000 objects with half excluded by `[files] exclude` (2026-11-12) | 0.19 s |

Measured again on 2026-12-07 with the schema rules (KL1101 to KL1106, all on by
default), on a slower machine of the same kind. Release builds, five runs each, back to
back: v0.20.3 (the first release after M3), `d398cce` (each schema rule validated on its
own) and the shared validation described in [Schema validation](#schema-validation). The
corpus gives 11,250 findings with each.

| Output | v0.20.3 | `d398cce` | Shared validation |
| --- | --- | --- | --- |
| `--format json` | 0.20 to 0.23 s | 0.23 to 0.27 s | 0.22 to 0.27 s |
| `--format json`, one thread | 0.39 to 0.49 s | 0.53 to 0.71 s | 0.48 to 0.63 s |
| `--format human` | 0.27 to 0.33 s | 0.34 to 0.40 s | 0.28 to 0.35 s |
| `--format json`, the same 10,000 objects in one file | 0.36 to 0.49 s | 0.65 to 0.78 s | 0.42 to 0.61 s |

One schema walk costs about 0.1 s for the 10,000 objects. A single file runs on one
thread, so four walks per object took the one file case to 0.65 to 0.78 s. Reading and
parsing that file alone (`--select KL0001`) takes 0.24 to 0.34 s.

Measured on 2026-12-29 (release builds, 4 cores, Linux cloud container) on one file of
the worst kind for the human renderer and one for the parser, at `7e836a4` and with the
[excerpts](#diagnostics-and-exit-codes) and the probe of the YAML layer
([our own YAML tree](#our-own-yaml-tree)):

| File | Output | `7e836a4` | After |
| --- | --- | --- | --- |
| 10,000 copies of one ConfigMap | `--format human` | 16.1 s | 0.22 to 0.25 s |
| 10,000 copies of one ConfigMap | `--format json` | 0.21 to 0.31 s | 0.18 to 0.19 s |
| A ConfigMap with 5,000 `\'` escapes | `--format human` | 9.6 s | 0.03 s |
| The same ConfigMap with `'` for `\'` | `--format human` | 0.02 s | 0.01 to 0.02 s |

The corpus holds the budget with room to spare. The 60 s of one large file, which is what
`helm template | kubelint check -` gives, came from rendering the whole file for each
finding. A finding no longer renders lines before its first label or after its last one,
and on 2026-12-29 the same file took 0.67 to 0.83 s, with and without the excerpts. The
2026-11-12 measurement counted 19,375 findings because KL2002 and KL2003 were still on by
default. Reading files one by one and walking excluded directories are not measurable at
this size.

**Why a generated corpus:** it is reproducible on any machine with no download, scales
to any size, and mixes the kinds and findings of a real repository.

**Why no timing check in CI:** shared CI runners vary by more than the budget's margin,
so a time limit would fail at random. The budget is measured by hand when the lint
path changes (for example after M4 schema validation).

**Rejected:** a public manifest collection as the corpus (needs the network and a
license check, and its size is fixed); a `criterion` benchmark (a new dependency, and it
measures library calls, not the binary users run); a CI time limit (flaky, see above).

## Dependencies

Pre-approved crates are declared in the root `Cargo.toml` under
`[workspace.dependencies]`. The policy for adding new ones is in
[`conventions.md`](conventions.md#dependencies).

| Crate | Used for |
| --- | --- |
| `saphyr-parser` | YAML event parsing with positions |
| `text-size` | `TextRange`/`TextSize` byte offsets (same types as rust-analyzer and Ruff) |
| `annotate-snippets` | rustc-style human output (the renderer rustc itself uses) |
| `clap` | CLI argument parsing (derive API) |
| `ignore` | fast, `.gitignore`-aware file discovery (from ripgrep) |
| `globset` | include/exclude globs in config |
| `rayon` | data parallelism over files |
| `serde`, `serde_json`, `toml` | config parsing, JSON/SARIF output and schema files |
| `anyhow` | error handling in the CLI binary only |
| `similar` | the unified diff of `kubelint check --diff` |
| `lsp-server` | the language server's protocol layer: message framing, stdio threads, the `initialize` handshake |
| `lsp-types` (`gen-lsp-types`) | the language server's message types |
| `insta` | snapshot tests (dev-dependency) |
| `assert_cmd` | CLI integration tests (dev-dependency) |
