# Roadmap

What comes next, in order. Within a milestone, items are listed so that each one only
needs the items above it. Work on the first unchecked item of the current milestone.

- Tick an item in the pull request that completes it.
- An item too big for one pull request is split in place into smaller items first.
- New items go at the end of their group, with a short reason when it is not obvious.
- When the current milestone has five or fewer open items, break the next outline into
  items.

## Current focus

**M4: Schema validation.** Check every built-in object against the real Kubernetes API
schema of a chosen version: unknown fields, wrong types, missing required fields, bad
enum values, and removed or deprecated API versions.

## Done

- **M0: Foundation** (2026-10-30). Vision, architecture, conventions, rule catalog,
  Cargo workspace with one crate per layer, CI on Linux, macOS and Windows.
- **M1: Walking skeleton** (2026-11-03). YAML tree with byte ranges and error recovery,
  Kubernetes object and workload views, the rule engine and its snapshot harness, KL0001,
  KL1001, KL1002, human output, `kubelint check` with Helm chart skipping.
- **M2: Configuration, output formats and the rule set** (2026-11-11). `kubelint.toml`
  with rule selection, severity overrides, `fail-on` and `[files] exclude`; the matching
  CLI flags; suppression comments; `kubelint rules` and `kubelint rule`; parallel
  linting with deterministic output order; JSON, SARIF and GitHub output; "did you
  mean" suggestions; the quantity and image reference parsers and the name and label
  validators; KL0002, KL0003, KL1003 to KL1011, KL2001 to KL2009 and KL3001 to KL3005.
- **M3: Ready for real use** (2026-11-15). The release workflow; the `kubelint/ignore`
  annotation; `cargo xtask gen-rule-docs` with a staleness test; user docs (getting
  started, suppressions, CI integration); the benchmark corpus and a measurement well
  inside the budget; real-world validation over 956 public objects, with each false
  positive fixed (KL1004 only within one file, `\'` in double-quoted scalars, secret
  switches in KL2008, template placeholders in KL1008 and KL1010, KL2002 and KL2003 off
  by default); a review of every message, help line and explanation; the
  pre-commit hook and the GitHub Action.

## M4: Schema validation (target: 2026-12-08)

- [x] Design: the [schema validation](architecture.md#schema-validation) section of
  `architecture.md` decides the schema source (OpenAPI v3 of `kubernetes/kubernetes`),
  the version window (the latest 4 minor releases), the storage format (a stripped JSON
  form per version, committed and embedded) and the validator (span-aware, our own)
- [x] `kubelint_schema` crate: the in-memory schema model (object properties, required
  fields, scalar types, `oneOf`, lists and maps) and a lookup by `apiVersion` and
  `kind`, tested with small hand-written schemas
- [x] `cargo xtask import-schemas`: turn the OpenAPI v3 files of one Kubernetes version,
  read from a local sparse checkout of its release tag, into
  `crates/kubelint_schema/schemas/<version>.json` and `schemas/sources.toml`, and a
  test that fails when a committed file was written by an older importer. The upstream
  files are not vendored (about 12 MB per version)
- [x] Import every version of the window and embed it in the binary; record the binary
  size
- [x] `--kubernetes-version` flag and `kubernetes-version` config key, defaulting to the
  latest supported version
- [x] End to end CI job, first piece: `cargo xtask e2e` splits a rule fixture into
  cases, applies each one to a real API server and compares its verdict with
  kubelint's; the `e2e` CI job runs it on every version of the window. It checks the
  Pod Security rules (KL2001 to KL2007) by the check the server names, and cases the
  server cannot judge carry an `# e2e-skip` marker with the reason
- [x] End to end check of the correctness rules KL1005, KL1006, KL1007, KL1009 and
  KL1011, each by the answer the server gives for its field and the stage that gives
  it (decoding, validation or a warning)
- [x] End to end check of KL1003, KL1008 and KL1010, each by the validation error that
  names its field. KL1003 and KL1008 cases are sent with `kubectl create`, because
  `kubectl apply` refuses objects without a `name`
- [x] End to end check of KL1001 and KL1002, by the error `kubectl` itself gives before
  it sends an object (`apiVersion not set`, `kind not set`, a kind it cannot look up),
  or the server's answer to an empty `apiVersion` on a core kind
- [x] End to end check of KL1004. A server dry run accepts both copies of a duplicate,
  so the check stores the cases in order with a real `kubectl create`, judges a copy by
  `AlreadyExists`, and deletes the cases before and after, finishing the namespaces it
  deletes through their `finalize` subresource
- [x] End to end check of KL2008, KL2009 and the reliability rules (KL3001 to KL3005):
  the server accepts every case, reported or not
- [x] End to end check of the syntax rules (KL0001 to KL0003): `kubectl` refuses as YAML
  exactly the cases KL0001 reports, and reads every KL0002 and KL0003 case
- [x] Span-aware validator that walks an object against its schema and stays silent on
  kinds it does not know (custom resources). User-provided CRD schemas come after M4
- [x] KL1101 `unknown-field`, with "did you mean" suggestions
- [x] KL1102 `invalid-field-type`, without reporting again the values KL1007, KL1009
  and KL1010 already report
- [x] KL1103 `missing-required-field`, first piece: report a `MissingField` problem only
  for a field on a hand-written list of fields the API server rejects when missing,
  each listed field with an end to end case: the `selector` and `template` of the
  `apps/v1` workloads, and the container `name` and `containerPort`. The OpenAPI
  `required` lists are not what the server enforces. A v1.37.3 server accepts a CRD
  version without `served` and a RoleBinding `roleRef` without `apiGroup`, but rejects
  a container port without `containerPort` (`Required value`) and a Service port
  without `port` (`Invalid value: 0`). The server also drops `status` on create, so
  nothing under it is reported. The design, with **Why** and **Rejected**, goes into
  `architecture.md` in the same PR
- [x] KL1103: add Service `ports[].port`, the CronJob `schedule` and `jobTemplate`, the
  Job `template`, the HorizontalPodAutoscaler `scaleTargetRef` and `maxReplicas` (with
  the `kind` and `name` of the target), and the pod `containers` (`PodSpec`), one end
  to end case per field
- [x] KL1106 `invalid-enum-value`, from a hand-written table of allowed values (the
  OpenAPI documents have none), starting with the fields users get wrong most
  (`imagePullPolicy`, `restartPolicy`, `protocol`, Service `type`)
- [x] API version lifecycle table, first piece: the removals of the Kubernetes
  deprecation guide (removed in, replacement), checked against the embedded schemas, and
  KL1104 `removed-api-version`. Removed versions are absent from the OpenAPI files, so the
  table is written by hand from the guide
- [x] KL1105 `deprecated-api-version`, first piece: the kinds that a default API server
  of the window accepts with a deprecation warning (`v1` `Endpoints` since 1.33), each
  with an end to end case judged by that warning
- [x] KL1104: the alpha and beta versions removed inside the window, which the deprecation
  guide does not list because no default server served them (comparing the embedded
  schemas finds them: `networking.k8s.io/v1beta1` `ServiceCIDR` and `IPAddress` and
  `storage.k8s.io/v1beta1` `VolumeAttributesClass` are gone in 1.37). Their replacement
  depends on the selected version
- [x] End to end server with `--runtime-config api/all=true`, so it serves the alpha and
  beta versions that no feature gate off by default hides (first piece of the KL1105
  item below)
- [ ] KL1105: the alpha and beta versions deprecated inside the window, read from the
  `APILifecycleDeprecated` methods of `zz_generated.prerelease-lifecycle.go` in
  `staging/src/k8s.io/api` (such as `resource.k8s.io/v1beta1`, deprecated in 1.35), each
  with an end to end case judged by the server's warning
- [x] Measure the lint time against the M3 benchmark with every schema rule enabled; fix
  hotspots if over budget
- [x] User docs: choosing the Kubernetes version, and what schema validation covers

## M5: Autofix and editor support (target: 2027-01-15)

- [ ] Design: an "Autofix" section in `architecture.md` that decides how fixes are
  applied (the edits of every fix of a file in byte order, skipping a fix that overlaps
  an earlier one, then linting the new text again until nothing changes or a pass limit
  is reached), what makes a fix safe or unsafe, how a fix treats a finding on an aliased
  node (an alias keeps its anchor's range, so an edit there changes every user of the
  anchor), what `--fix` prints and which exit code it returns, how it treats standard
  input and suppressed findings, and how a fix is checked end to end (the fixed file
  passes the API server dry run)
- [ ] Apply fixes: a function in `kubelint_linter` that takes a file's text and its
  diagnostics and returns the fixed text and the fixes it applied, with tests for
  overlapping fixes, a fix that makes another one unnecessary and a fix that never
  converges
- [ ] End to end check of fixes: `cargo xtask e2e` applies the fixes of each reported
  case and sends the fixed text to the server, which must accept the rule's field
- [ ] First safe fixes, each with an end to end case whose fixed text the server
  accepts: quote a KL1009 env value, and quote a KL1102 scalar where a string belongs
- [ ] `kubelint check --fix`, `--diff` (print a unified diff, change nothing) and
  `--unsafe-fixes`, with the findings left after fixing in every output format. Human
  output marks a finding that `--fix` can fix, and the summary counts them
- [ ] First unsafe fixes, each with an end to end case whose fixed text the server
  accepts: rename a KL1101 key to its "did you mean" suggestion unless the mapping
  already has that key (no fix when the help names a later Kubernetes version), and add
  `allowPrivilegeEscalation: false` for KL2002, after which `restricted` no longer
  reports the container (unsafe, as the container may need the privilege)
- [ ] Design: choose the LSP library (`lsp-server`, `tower-lsp` or `async-lsp`) and the
  threading model, recorded in `architecture.md` with **Why** and **Rejected**
- [ ] Move the settings code (`crates/kubelint/src/settings.rs`: reading `kubelint.toml`
  and merging it with the flags) into a library crate, so the language server resolves
  settings like `kubelint check`
- [ ] `kubelint_lsp` crate and `kubelint server`: publish diagnostics on open, change and
  save, with UTF-16 positions from `LineIndex`, reading `kubelint.toml` from the
  workspace
- [ ] Code actions: each fix as a quick fix, and one that adds a
  `# kubelint-disable-next-line <CODE>` comment (not for KL0001, which cannot be
  silenced)
- [ ] VS Code extension in `editors/vscode/`: starts `kubelint server` (found on `PATH`
  or through a setting), built into a `.vsix` and tested in CI. Publishing it to the
  marketplace needs an account (see Backlog)
- [ ] Attach the `.vsix` to each GitHub Release, through a custom publish job set up in
  `dist-workspace.toml` like the ghcr.io image
- [ ] User docs: autofix, and editor setup for VS Code (installing the `.vsix` from a
  release) and for any editor with an LSP client

## Known gaps

Small problems found along the way. Fix one when it fits a milestone, or schedule it.

- A file that is not valid UTF-8 stops the run with exit code 2. A per-file finding
  would be friendlier, but needs a new rule code. This includes UTF-16 with a byte order
  mark, which Windows PowerShell 5.1 writes with `>` and kubectl accepts, and it
  contradicts "invalid YAML is a finding" in `architecture.md`. In a directory search,
  one such file stops the whole run, so no result comes out for any other file.
- KL0002 does not check the `items` wrapper of a `kind: List`.
- An empty selector (`selector: {}`) on an `apps/v1` workload is rejected by the API
  server but not reported. The API server's validation code rejects it, not the OpenAPI
  schema, so M4 schema rules will not catch it: it needs its own correctness rule.
- A namespaced object without `namespace` and the same object with
  `namespace: default` are not reported as KL1004 duplicates.
- KL2007 reports a socket file only. A `hostPath` on a directory that holds one
  (`/var/run`, `/run/containerd`) gets the KL2005 warning, not the KL2007 error.
- KL1009, KL1011 and KL2008 each walk `env` and read `name` and `value` by hand. A
  `Container::env_vars()` view in `kubelint_k8s` would share that.
- KL2002 and KL2009 share the same lookup of one boolean `securityContext` field
  (wrong value, unset or null, or a schema problem). A helper in `security/mod.rs`
  would share it.

- KL0003 points every bad rule in a `kubelint/ignore` annotation at the whole value,
  not at the rule's own text, and says nothing about a list or mapping value or an
  annotation on a `kind: List` itself. A number or boolean value gets "not a rule code or
  name" without saying it must be a string, and `null` or `~` is reported although the
  API server accepts it. A list separated by spaces (`KL2001 KL3001`, `KL2001 -- reason`)
  gets the same message, with no hint that rules are separated by commas.

- KL1008 checks names only for the kinds in `BuiltinKind`. The API server also checks
  the names of other built-in kinds (`Node`, `EndpointSlice`) and of every custom
  resource as a DNS subdomain, so those could be checked with the "most kinds" format.
- KL1004 and KL1008 know the scope of the kinds in `BuiltinKind` only. A built-in
  cluster-scoped kind outside it (`Node`, `RuntimeClass`, `CSINode`, `APIService` and
  the rest) keeps its written `metadata.namespace`: KL1008 reports an invalid one and
  KL1004 tells two such objects apart, although the API server ignores it. Adding the
  kinds fixes it.

- The nightly release workflow treats every change under `crates/` as code, so a change
  that touches only `crates/xtask` publishes a release with an unchanged binary.

### YAML layer

- `saphyr-parser` stops flow collections nested deeper than 255 levels, so kubelint
  reports KL0001 on flow nesting from 256 to 9,999 levels that kubectl accepts. That
  error gets the "fix the YAML syntax" help, not the one for the alias and nesting limits.
- Explicit tags (`!!str`, `!!int`) are ignored, and a float out of range (`1e400`) is
  read as a number where kubectl keeps a string. KL1102 reports both
  (`data: {k: !!str 8080}`, `replicas: !!int "3"`, `data: {k: 1e400}`), although the
  server accepts them.
- An alias to an anchor in another document is read as null, with no finding.
- An alias keeps the range of its anchor, so a finding on an aliased node points at the
  anchor: KL1103 reports a container written as `- *base` at the `&base` mapping, and a
  suppression comment next to the alias does not apply.
- A block scalar's range ends at the next token, so a finding on it highlights the
  lines after it.
- CR-only line endings put every position on line 1, and a UTF-8 byte order mark counts
  as a column.
- KL0001 misses YAML that kubectl refuses: a complex key (`data: {? [a, b] : c}`,
  "invalid map key"), a `%YAML 1.3` directive and invalid `!!binary` base64. In a file
  with an unclosed flow mapping followed by an unclosed quote in a later document, it
  reports only the quote.
- Mapping keys are read as written, but kubectl types them like values: `yes`, `y`, `on`
  and `true` become the key `"true"`, `1` and `01` become `"1"`, and a float key becomes a
  32-bit decimal (`2.718281828459045` becomes `"2.7182817"`). Of keys that collide this
  way, kubectl keeps the last one without a word, and KL0002 misses it. KL1010 reports
  label keys the server accepts (`.5` and `+1` arrive as `"0.5"` and `"1"`) and misses
  `1e20` (`"1e+20"`, rejected). KL1005 reports a selector `on: a` against a template
  label `"true": a`, which the server accepts. KL1101 names a key such as `on` as written
  (`spec.on`), where the server says `spec.true`, and may suggest a field for it. A null key (`~`) or a key in the unsigned
  64-bit range makes kubectl refuse the document, with no finding.
- A plain `.inf` or `.nan` anywhere makes kubectl refuse the file (`json: unsupported
  value: +Inf`), with no finding except where a rule reads the value as a number
  (KL1007, KL1009, KL1010).
- Because explicit tags are ignored, `!!str 12` as an env value gets KL1009 although
  kubectl sends a string, and `!!int "12"` or `!!bool "yes"` gets nothing although
  kubectl rejects it.
- A tab right after a block `-`, or after the `:` of a `? key` line, is accepted although
  kubectl refuses the file ("found character that cannot start any token").
- Each double-quoted scalar with a `\'` escape makes the builder parse the file again,
  so 5,000 such lines take about 7 seconds.

### Rules

- No rule covers several `baseline` checks (see Rule ideas), so the default security
  rules check only part of `baseline`.
- Some rule fixtures encode a verdict the API server gives differently, each marked in
  the end to end check. KL1001 and KL1002 pass configuration files and mappings that
  are not objects, which kubectl refuses (`apiVersion not set`, `kind not set`). KL1006
  passes repeated empty or missing container names, which the server also reports as
  duplicates (`Duplicate value: ""`). The server never names the ReplicationController
  selector case of KL1010, and it accepts the CronJob `jobTemplate.metadata.labels`
  case, though the CronJob controller copies those labels into each Job, which the
  server rejects.
- KL1001 passes a malformed `apiVersion` such as `apps/`, which the server answers with
  `the server could not find the requested resource`. The end to end check reads that
  answer as KL1001's for an empty `apiVersion`, so such a case would need a marker.
- KL1005 passes a selector that `kubectl apply` and `kubectl create` both reject, for
  different expressions: `Exists` and `DoesNotExist` on template labels set to null
  (apply drops them, create keeps them as `""`).
- KL1102 passes an integer outside the range of its field (`replicas: 3000000000`, an
  `int32`), which the server rejects, because the stripped schema drops `format`.
- KL1103 follows the OpenAPI `required` lists, so it misses what the server requires
  beyond them (all rejected by a v1.37.3 server): a Pod, workload, Job, CronJob or
  HorizontalPodAutoscaler without `spec` or with `spec: ~`, a ReplicaSet without a
  `template`, a Job `template` or CronJob `jobTemplate` without `spec`, a Service that is
  not headless without `ports`, and a `scaleTargetRef` without `apiVersion`. It also
  passes values that are present but empty, which the server answers with `Required
  value`: a container `name: ""`, `containers: []` and `schedule: ""`.
- KL1106 checks a `restartPolicy` against the values a pod accepts, but a v1.37.3 server
  accepts only `Always` in a workload template and only `OnFailure` or `Never` in a Job
  template. It does not check other fields with a fixed set of values yet, such as the
  `protocol` of an EndpointSlice port, a Service `externalTrafficPolicy`, a volume
  mount's `mountPropagation` or the `restartPolicy` of a container.
- KL1104 follows the deprecation guide, which lists only versions a default server
  served. Older removals of alpha versions (`batch/v2alpha1` `CronJob`,
  `settings.k8s.io/v1alpha1` `PodPreset`) and `apps/v1beta1` and `apps/v1beta2`
  `ControllerRevision` are not reported. Nothing reports a removed version written with
  a kind it never served (`apps/v1beta2` `Ingress`), which kubectl cannot look up either.
- KL1104 and KL1105 check the items of a `kind: List` but not those of a typed list:
  a `kind: EndpointsList` with a `v1` `Endpoints` item gets no finding, although the
  server warns about it.
- KL1106 does not check the `imagePullPolicy` of an ephemeral container
  (`EphemeralContainer` is not in `ALLOWED_VALUES`), so `always` there gets no finding.
- KL1101 suggests nothing for two swapped letters (`tpye` for `type`), because the edit
  distance counts a swap as two edits, and a four letter key allows one.
- KL2003 does not use `--kubernetes-version`: it passes a `hostUsers: false` workload
  that runs as root, which `restricted` accepts from 1.35 but flags on 1.34.
- The end to end check skips reported cases that also test input the server rejects
  first: unnamed containers, non-ASCII names or ephemeral containers (KL2001, KL2002,
  KL2003, KL2006), non-ASCII labels (KL2004, KL2007), a `hostPath` without a path or a
  volume without a name (KL2005, KL2007). So the flow style and non-ASCII cases of
  KL2004, KL2005 and KL2007 and the only reported Pod case of KL2005 are never checked.
  KL2008, KL2009 and KL3001 to KL3004 skip their cases with unnamed containers,
  non-ASCII container names and ephemeral containers the same way, KL3004 its case with
  every probe handler type, KL3005 its flow style StatefulSet with a non-ASCII name and
  its Deployment without a name, KL2008 its case with an env var without a name, and
  KL2009 its pod-level `securityContext` case, the only one with a privileged container
  and a Linux pod, which the server accepts once `readOnlyRootFilesystem` is moved off
  the pod. Splitting each case into a valid part and an invalid one would check them.
  Only KL2003 has a checked case with init containers, and none can have ephemeral
  containers, which the server refuses on create.
- KL1011 passes a repeated env name made of spaces (`" "`), which the server warns about
  (`hides previous definition`), marked in the end to end check.
- KL1010 checks workload and Service selectors only. PodDisruptionBudget, NetworkPolicy
  and PersistentVolumeClaim selectors, `matchExpressions`, `nodeSelector` and topology
  spread selectors are not checked, although the server rejects bad values there.
- KL1008 is silent on a `metadata.namespace` made of spaces, which the server answers
  with NotFound, and nothing reports a built-in kind written in the wrong case
  (`kind: configmap`), which the server rejects.
- KL3003 is silent on image references the server accepts but no registry serves
  (`nginx:`, `:1.0`, `Nginx:1.0`, `nginx::1`, a short digest) and on the ones the server
  rejects (an empty image, leading or trailing whitespace).
- `docs/rules/README.md` says Kubernetes expands `$(VAR)` only in `command`, `args` and
  `env`; the kubelet also expands it in `volumeMounts[].subPathExpr`.
- The "Use instead" examples of KL3001 and KL3002 each get the other rule's warning.
- KL1005 skips a pod template without `spec`. KL1007 misses PersistentVolume capacity,
  generic ephemeral volume claim templates and autoscaler targets. KL3005 misses `1.0`,
  `1.` and `!!int "1"`. KL3003 reports `nginx/`, `/nginx` and `a/b/` as unpinned. KL2008
  reports values that are file paths (`GOOGLE_APPLICATION_CREDENTIALS`) and misses the
  suffixes `PASS`, `PWD` and `PASSPHRASE`. KL2005 never reports a runtime socket, even
  when KL2007 is off.
- Some rule explanation examples are not complete objects. An explanation is right only
  once its examples ran against the API server or in a container.

### CLI and output

- The same file under two spellings is linted twice. `exclude` patterns with a leading
  `./` or `/` or a trailing `/` match nothing. Flag selectors are not trimmed.
  `[lint.severity]` errors suggest categories, which it rejects.
- `kubelint-disable-next-line` before a blank line silences nothing, a misspelled
  directive is a plain comment, and a Go template outside a chart gets a bare KL0001.
- The Actions runner shows at most 10 annotations per type in a step, which the docs do
  not say. Standard input appears as a file named `<stdin>` in SARIF and GitHub output.
  SARIF output has no cap at GitHub's 25,000 results and no `partialFingerprints`.
- Human output puts a position at the end of a file elsewhere than the other formats.
  On Linux, `\` in a path becomes `/` and a directory named `c:` reads as a drive. A
  closed pipe exits with code 2, or panics when stderr is closed too. An empty
  `NO_COLOR` disables color. YAML escapes put control characters into GitHub output.
- UTF-16 columns are counted from the line start for every finding, which is slow when
  thousands of findings share one long line.
- Human output renders every line between a finding and its related location, so its
  time grows with the square of the distance: 10,000 duplicate objects in one file
  (KL1004) take 6 seconds, against 0.15 seconds in JSON.
- Human output counts columns in characters, which the docs do not say.
- The error for a repeated `[lint.severity]` rule never names the other key.

### Releases and CI integration

- `cargo install --git` builds with the user's default toolchain, not the pinned one.
- The Action's SARIF mode prints nothing and fails the step when there are findings,
  fails on an output path in a missing directory, and leaves an empty file on exit code
  2. Its `args` take quotes and globs literally, a `version` without `v` gives a bare
  404, and CI never runs the path where a tag pins the version.
- The hook's `types: [yaml]` also matches `.clang-format` and similar files.
- The SARIF upload snippet may need `actions: read` in private repositories, as
  GitHub's docs say (not run).
- `CONTRIBUTING.md` step 5 runs only the linter tests, and nothing ties the catalog in
  `docs/rules/README.md` to the registry.
- `e2e-apiserver.sh` reports a network failure as an unknown version.

## Rule ideas

Not in the catalog yet. Add one to [`rules/README.md`](rules/README.md) with a reason
before building it.

- `requests` greater than `limits`.
- Negative quantities.
- Non-string values in `ConfigMap.data` and in annotations.
- Annotation key syntax.
- `matchExpressions` key and value syntax.
- An alpha or beta group version that a default API server does not serve (the 1.34
  OpenAPI documents list `certificates.k8s.io/v1alpha1` `ClusterTrustBundle`, and a
  default 1.34 server answers `no matches for kind`). The schema validator checks such
  objects as known kinds.
- An `apiVersion` that is newer than the selected Kubernetes version (it exists in a
  later version of the window). The schema validator skips it like a custom resource.
- CronJob names longer than 52 characters.
- The `baseline` Pod Security checks that no rule covers: `hostPort`, an `Unconfined`
  seccomp or AppArmor profile, unsafe sysctls, SELinux type and user options,
  `hostProcess`, and `procMount` (rejected by baseline on 1.34 only).

## Backlog

Not scheduled. Items marked *non-goal* are excluded by [`vision.md`](vision.md) and are
never built. The others need an account or a token the routine does not have.

- Native Helm chart and Kustomize input (*non-goal*).
- Browser playground with WebAssembly (*non-goal*).
- User-defined rules or policies (*non-goal*).
- Publishing to crates.io (needs a crates.io token).
- A PyPI wheel, so the pre-commit hook installs kubelint itself (needs a PyPI account).
- Distribution through Krew or the VS Code marketplace (needs accounts).
