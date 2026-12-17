# Roadmap

What comes next, in order. Within a milestone, items are listed so that each one only
needs the items above it. Work on the first unchecked item of the current milestone.

- Tick an item in the pull request that completes it.
- An item too big for one pull request is split in place into smaller items first.
- New items go at the end of their group, with a short reason when it is not obvious.
- When the current milestone has five or fewer open items, break the next outline into
  items.

## Current focus

**M6: The whole `baseline` standard, and fewer blind spots.** A rule for every check
of the `baseline` Pod Security Standard, then the correctness and editor gaps found
along the way.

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
- **M4: Schema validation** (2026-12-08). The `kubelint_schema` crate with the OpenAPI
  schemas of the latest four minor releases (1.34 to 1.37) embedded,
  `--kubernetes-version`, the span-aware validator, KL1101 to KL1106, the API version
  lifecycle tables (the deprecation guide, and the alpha and beta versions removed or
  deprecated inside the window), the end to end check of every rule fixture against a
  real API server of each version, a benchmark measurement with every schema rule
  enabled, and the user docs on schema validation and choosing the Kubernetes version.
- **M5: Autofix and editor support** (2026-12-14). `Linter::fix` with overlapping,
  aliased and non-converging fixes handled, the end to end check of fixed text,
  `RuleMeta::fix` in `kubelint rules` and the rule pages, the `byte` and `date-time`
  string formats in the embedded schemas, `kubelint check --fix`, `--unsafe-fixes` and
  `--diff`, a fix note and count in human output, safe fixes for KL1009 and KL1102 and
  unsafe ones for KL1101, KL2002 and KL2009, the `kubelint_settings` crate,
  `kubelint server` with diagnostics, each fix as a quick fix and a suppression comment
  action, the VS Code extension tested in CI and attached to each release, and the user
  docs on autofix and editors.

## M6: The whole `baseline` standard, and fewer blind spots (target: 2027-02-15)

Every check of the `baseline` Pod Security Standard gets a rule, so the default security
rules agree with a cluster that enforces `baseline`. Then the correctness gaps that the
API server rejects but kubelint passes, and the editor gaps found in M5. Each new
`baseline` rule gets a `PodSecurity(Level::Baseline)` end to end check
(`crates/xtask/src/e2e.rs`) whose needle is the Pod Security check's name, as KL2001 and
KL2004 to KL2007 have.

**Why:** the vision's three problem areas are broken manifests, security risks and
reliability. M4 covers what the server rejects, while the default security rules still
check only part of `baseline`, the standard Kubernetes defines as the minimum that
prevents known privilege escalations, so a manifest kubelint passes can still be refused
by Pod Security admission. Each `baseline` check is small, has a server that can judge
it end to end, and fires rarely, which fits the low-noise pillar.

**Rejected:** a milestone of YAML layer gaps first (each is rare, and most are kubectl's
own parsing behavior); more reliability rules first (opinionated, so they ship off and
help fewer users); publishing the extension to the marketplace (needs an account, see
Backlog).

- [x] Catalog: add `planned` rows in `docs/rules/README.md` for the eight `baseline`
  checks that no rule covers, one rule per Pod Security check (KL2010 to KL2017), with
  each check's fields and allowed values read from the Pod Security admission source of
  1.37 and the versions where they differ
- [x] KL2010 `host-port`
- [x] KL2011 `unconfined-seccomp-profile`: `seccompProfile.type: Unconfined` on the pod
  or a container
- [x] KL2012 `unconfined-apparmor-profile`: an `appArmorProfile.type: Unconfined` field,
  or a `container.apparmor.security.beta.kubernetes.io/*` annotation other than
  `runtime/default`, `localhost/*` or empty
- [x] KL2013 `unsafe-sysctl`, with the allowed list of the selected
  `--kubernetes-version` (1.37 allows two more than 1.34 to 1.36)
- [x] KL2014 `custom-selinux-options`
- [x] KL2015 `windows-host-process`
- [x] KL2016 `probe-or-lifecycle-host` (`hostProbesAndHostLifecycle`, a `baseline` check from 1.34)
- [x] KL2017 `unmasked-proc-mount`: a `procMount` other than `Default` is rejected by
  validation unless `hostUsers: false`, and by `baseline` on 1.34 even then (through
  `--kubernetes-version`)
- [x] KL1012 `empty-selector`: an empty selector (`selector: {}`) on an `apps/v1`
  workload, which the API server rejects
- [x] KL0004 `invalid-encoding`: a file that is not valid UTF-8 is read as kubectl reads
  it, with a finding for each invalid sequence, and UTF-16 with a byte order mark is
  read and fixed in UTF-16, instead of stopping the run with exit code 2
- [x] The language server reloads `kubelint.toml` when it changes on disk, through
  `workspace/didChangeWatchedFiles`
- [ ] A "fix all" code action (`source.fixAll.kubelint`) that applies every safe fix of
  a document, as `kubelint check --fix` does

## M7: Beyond the schemas (target: 2027-03-31)

M4 checks every object against the OpenAPI schemas, but the server's validation code
rejects more than the schemas describe. Each item closes a known gap or a rule idea
below where kubelint passes an object the server refuses. Its fixture cases are checked
against the API servers of the whole window, except where an item says otherwise.

**Why:** the M4 promise is "catches everything the API server would reject", and the
known gaps list where it does not hold yet. A false pass sends the user to
`kubectl apply` to find out. Finding out before that is what kubelint is for. Each gap
has a server that judges it end to end, and none needs a new dependency.

**Rejected:** rules for the `restricted` Pod Security Standard next (most manifests
leave its settings out, so its rules would ship off like KL2002 and KL2003 and help
fewer users); more reliability rules (opinionated, so they ship off too); the YAML layer
gaps first (each is rare, and most are kubectl's own parsing behavior).

- [ ] KL1103 reports a missing or null `spec` on a Pod, workload, Job, CronJob or
  HorizontalPodAutoscaler, which the server requires although the schema does not
- [ ] KL1103 reports the nested fields the server requires beyond the schema: a
  ReplicaSet `template`, a Job `template.spec` or CronJob `jobTemplate.spec`, `ports` on
  a Service that is not headless, and `scaleTargetRef.apiVersion`
- [ ] KL1103 reports a required value that is present but empty: a container
  `name: ""`, `containers: []` and a CronJob `schedule: ""`
- [ ] KL1106 checks a pod template's `restartPolicy` by where it is (only `Always` in a
  workload, `OnFailure` or `Never` in a Job)
- [ ] KL1106 checks a container's `restartPolicy`, through `--kubernetes-version`: 1.34
  drops an unknown value on a regular container, while 1.37 rejects it
- [ ] KL1106 checks more fields with a fixed set of values: a Service
  `externalTrafficPolicy`, a volume mount's `mountPropagation`, an EndpointSlice port's
  `protocol`, and the `imagePullPolicy` of an ephemeral container (checked against the
  upstream validation source only, since the server refuses ephemeral containers on
  create)
- [ ] KL1102 reports an integer outside the range of its field (`replicas: 3000000000`
  for an `int32`). This keeps `format` in the embedded schemas, so it edits the decision
  in `architecture.md` that drops every `format` but `byte` and `date-time`
- [ ] A new correctness rule for a `byte` field (Secret `data`, ConfigMap `binaryData`,
  `caBundle`) whose value is not valid base64, with a hint to use `stringData`
- [ ] KL1010 checks `nodeSelector` and the label selectors of PodDisruptionBudget,
  NetworkPolicy, PersistentVolumeClaim and topology spread constraints
- [ ] KL1010 checks the keys and values of `matchExpressions`
- [ ] KL1004 and KL1008 know the scope of the built-in cluster-scoped kinds outside
  `BuiltinKind` (`Node`, `RuntimeClass` and the rest)
- [ ] KL1008 checks the names of built-in kinds outside `BuiltinKind` and of custom
  resources as DNS subdomains

## Known gaps

Small problems found along the way. Fix one when it fits a milestone, or schedule it.

- Positions in a UTF-16 file, or after a sequence KL0004 reports, are offsets into the
  decoded text, so JSON `offset` and byte columns do not match the file's bytes there.
  `--diff` on a UTF-16 file prints a UTF-8 diff, which `patch` cannot apply to the file.
- KL0002 does not check the `items` wrapper of a `kind: List`.
- A string written with an explicit `!!str` tag that looks like a number (`host: !!str 42`)
  is skipped as a schema problem by KL2013, KL2014 and KL2016 (`written_string` in
  `security/mod.rs`), although the server reads it as a string and Pod Security rejects
  it.
- A pod sysctl with an empty, null or missing `name` is rejected by validation
  (`Required value`) but not reported: the schema allows it, and KL2013 skips it.
- A namespaced object without `namespace` and the same object with
  `namespace: default` are not reported as KL1004 duplicates.
- KL2007 reports a socket file only. A `hostPath` on a directory that holds one
  (`/var/run`, `/run/containerd`) gets the KL2005 warning, not the KL2007 error.
- KL1009, KL1011 and KL2008 each walk `env` and read `name` and `value` by hand. A
  `Container::env_vars()` view in `kubelint_k8s` would share that.
- KL2002 and KL2009 share the same lookup of one boolean `securityContext` field
  (wrong value, unset or null, or a schema problem). A helper in `security/mod.rs`
  would share it.
- A fix that inserts a line writes the line ending of the file's first line, as
  `architecture.md` specifies, so a file whose first line ends in LF and the others in
  CRLF gets LF lines among CRLF ones (KL2002's and KL2009's fixes, found by KL2002's
  self-review).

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

- The CLI tests repeat their helpers: `without_timing` and a temporary project type are
  written again in `crates/kubelint/tests/cli.rs`, `gitignore.rs` and `fix.rs`. A shared
  `tests/common/mod.rs` would hold them. Nothing tests `--fix` on a file that cannot be
  written (the tests may run as root, which writes read-only files), nor a fix that
  fails, which needs a rule with a broken fix.

- The language server lints a Helm chart template opened with the `yaml` language,
  which `kubelint check` skips, so it shows KL0001 there. It ignores the deprecated
  `rootUri` of a client that sends no `workspaceFolders`, and workspace folders added or
  removed after start (`workspace/didChangeWorkspaceFolders`), so such documents use
  the settings found from their own directory. Its comment quick fix adds a second
  comment line when a `kubelint-disable-next-line` comment already sits above the line,
  instead of adding the rule to it, and there is no "fix all" (`source.fixAll`) action
  (scheduled in M6).
  Where a comment would not work (a line inside a scalar of several lines, a value whose
  anchor or tag is on the line above) no comment is offered, and nothing else silences
  that one line.
- The language server learns that `kubelint.toml` changed only from a client that
  watches files for it (`workspace/didChangeWatchedFiles` with dynamic registration) or
  sends `didSave` for it. Neovim on Linux watches only when its configuration asks for it
  (`docs/user/editors.md`), and other clients may not watch at all, so there a change
  applies after a server restart. The watched patterns cover the workspace folders only,
  so a configuration above a folder or next to a document outside every folder is not
  watched either (a `RelativePattern` for each such directory would fix it). A client
  that also syncs TOML documents sends `didSave` and the watched change for one save, so
  the server reloads twice and shows an invalid configuration's error twice.
- A `kubelint-disable-next-line` comment on the first line of a file that starts with a
  UTF-8 byte order mark silences nothing, so the language server offers no comment for a
  finding on the first line of such a file. kubectl accepts the commented file.

- `npm audit` in `editors/vscode/` reports 6 vulnerabilities (1 low, 4 moderate, 1
  high) in dev dependencies only: `serialize-javascript`, `diff`, `glob` and `minimatch`
  through `mocha` 11.7.5, and `minimatch` through `@vscode/vsce` 4.1.1. Nothing in the
  `.vsix` uses them (`npm audit --omit=dev` finds nothing). `mocha` 12 fixes its share but
  cannot run in VS Code 1.91.
- When `kubelint server` cannot start, VS Code shows two error messages, the client
  library's and the extension's, and no test sees the second one: each extension gets
  its own `vscode` API object, so a test cannot replace `showErrorMessage`.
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
- A plain scalar after an anchor and a comment (`value: &a # c` with `12` on the next
  line) gets a range that starts at the comment. KL1009 offers no fix for it.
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
  kubectl rejects it. KL1009 offers no fix for a tagged value, since quoting keeps the
  tag, and its help line still says to quote it.
- A tab right after a block `-`, or after the `:` of a `? key` line, is accepted although
  kubectl refuses the file ("found character that cannot start any token").
- Each double-quoted scalar with a `\'` escape makes the builder parse the file again,
  so 5,000 such lines take about 7 seconds.

### Rules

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
- KL1105's `certificates.k8s.io/v1alpha1` `ClusterTrustBundle` row (1.34 to 1.36) is
  checked against the upstream lifecycle files only: a feature gate that is off by
  default hides it from the end to end server, even with `--runtime-config api/all=true`.
  The rows deprecated in 1.37 (`admissionregistration.k8s.io/v1beta1`,
  `certificates.k8s.io/v1beta1` and `storagemigration.k8s.io/v1beta1`) are served with a
  warning on 1.37 but have no fixture case.
- Importing a new Kubernetes version fails a test until the alpha and beta kinds it
  removed are in KL1104's `PRERELEASE_REMOVED`, but nothing flags a new deprecation for
  KL1105's `PRERELEASE_DEPRECATED`: read the `zz_generated.prerelease-lifecycle.go` files
  of the new tag by hand.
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
- Three `self_update` snapshot tests fail when `CARGO_TARGET_DIR` contains `..`
  (`<scratch>/wt/../target-wt`): the binary prints its resolved path, while
  `crates/kubelint/tests/self_update.rs` replaces the unresolved `exe.display()` with
  `[EXE]`. The same worktree passes with the resolved path. Replacing the canonical path
  too would fix it.

## Rule ideas

Not in the catalog yet. Add one to [`rules/README.md`](rules/README.md) with a reason
before building it.

- `requests` greater than `limits`.
- Negative quantities.
- Non-string values in `ConfigMap.data` and in annotations.
- Annotation key syntax.
- An alpha or beta group version that a default API server does not serve (the 1.34
  OpenAPI documents list `certificates.k8s.io/v1alpha1` `ClusterTrustBundle`, and a
  default 1.34 server answers `no matches for kind`). The schema validator checks such
  objects as known kinds.
- An `apiVersion` that is newer than the selected Kubernetes version (it exists in a
  later version of the window). The schema validator skips it like a custom resource.
- A Secret `data` value that is valid base64 but looks like a plain value
  (`password: "1234"` is stored as the bytes `d7 6d f8`), with a hint to use
  `stringData`.

## Backlog

Not scheduled. Items marked *non-goal* are excluded by [`vision.md`](vision.md) and are
never built. The others need an account or a token the routine does not have.

- Native Helm chart and Kustomize input (*non-goal*).
- Browser playground with WebAssembly (*non-goal*).
- User-defined rules or policies (*non-goal*).
- Publishing to crates.io (needs a crates.io token).
- A PyPI wheel, so the pre-commit hook installs kubelint itself (needs a PyPI account).
- Distribution through Krew or the VS Code marketplace (needs accounts).
