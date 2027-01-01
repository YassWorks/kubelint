# Roadmap

What comes next, in order. Within a milestone, items are listed so that each one only
needs the items above it. Work on the first unchecked item of the current milestone.

- Tick an item in the pull request that completes it.
- An item too big for one pull request is split in place into smaller items first.
- New items go at the end of their group, with a short reason when it is not obvious.
- When the current milestone has five or fewer open items, break the next outline into
  items.

## Current focus

**M11: The last of the server's rejections.** The objects a v1.38.0 server rejects that
the rule ideas and known gaps list, each closed by a rule or a wider existing one.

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
- **M6: The whole `baseline` standard, and fewer blind spots** (2026-12-18). KL2010 to
  KL2017, one rule per `baseline` Pod Security check that no rule covered, each with a
  Pod Security end to end check; KL1012 for empty selectors; KL0004 for files that are
  not valid UTF-8; the language server reloading `kubelint.toml` when it changes on
  disk; and the `source.fixAll.kubelint` action.
- **M7: Beyond the schemas** (2026-12-24). KL1103 for the `spec` and nested fields the
  server requires and for required values that are empty; KL1106 for a pod template's
  and a container's `restartPolicy`, `podFailurePolicy` and more fields with a fixed set
  of values; KL1102 for integers outside their field's range; KL1107 for invalid base64;
  KL1010 for `nodeSelector`, every label selector, `matchExpressions` and affinity
  terms; KL1004 and KL1008 knowing the scope of every built-in cluster-scoped kind; and
  KL1008 checking the names of the other built-in kinds. Custom resource names stay
  unchecked (`rules/README.md`).
- **M8: Kubernetes 1.38, and the rest of the server's checks** (2026-12-27). The version
  window moved to 1.35 to 1.38, with 1.38 the default; KL1010 for the `topologyKey`,
  `matchLabelKeys` and `mismatchLabelKeys` of affinity terms and spread constraints;
  KL1008 for the names of IPAddress, StorageVersion and LeaseCandidate, and for
  APIService and ClusterTrustBundle names against their `spec`; KL2004 for a
  container's `hostCgroupNamespace`; and the end to end check defining the `example.com`
  custom resource kinds of the fixtures.
- **M9: The whole `restricted` standard** (2026-12-28). KL2018 to KL2022, one rule
  off by default for each `restricted` Pod Security check without one
  (`seccompProfile_restricted`, `capabilities_restricted`, `restrictedVolumes`,
  `procMount_restricted` and `cgroupOptions`), KL2018 to KL2021 each with a Pod Security
  end to end check at the `restricted` level (KL2022's reported cases are skipped, as
  its gate is off by default, and its PR shows them on a server with the gate on), and
  the user docs page `user/pod-security.md` that maps
  every check to its rule.
- **M10: Resources, rollouts and the objects around a workload** (2026-12-29). KL1007
  for negative quantities; KL1013 for a request above its limit, or different from it
  for a resource a node cannot overcommit; KL1014 for a rolling update with `maxSurge`
  and `maxUnavailable` both 0; and the reliability rules KL3006 (a disruption budget
  that allows no eviction, off by default), KL3007 (a Service that selects no pod
  template of its file) and KL3008 (a workload that sets `replicas` while an autoscaler
  in its file scales it).

## M11: The last of the server's rejections (target: 2027-01-31)

The rule ideas and known gaps hold a list of objects that a v1.38.0 server or kubectl
rejects while kubelint reports nothing: a `dnsPolicy` or `terminationMessagePolicy` in
the wrong case (`Unsupported value`), a request without a limit for a resource a node
cannot overcommit, a container limit above the pod's, a claim for zero storage, a
LimitRange ratio below 1, an annotation key that is not a qualified name
(`metadata.annotations: Invalid value`), an `apiVersion` or `kind` that is not a string
(kubectl answers `apiVersion isn't string type` before it sends anything), a built-in
kind in the wrong case (`no kind "configmap" is registered`) and a StatefulSet
`maxUnavailable` of 0 (`cannot be 0`). Each item closes one or two of them, with the end
to end check of its fixture against a real API server of every version of the window,
or an `# e2e-skip:` line for a case kubectl refuses before it sends the object.

**Why:** M4's goal in [`vision.md`](vision.md) is to catch everything the API server
would reject, and every item here is a rejection someone met and recorded. M10 rejected
a milestone of known gaps because they fit the milestones they touch, but these touch
no planned milestone: they are the correctness checks left over once M4 to M10 shipped,
so they would wait forever without one of their own. Each one is small, reads only the
object it reports, and fits a rule that exists or a new code in the correctness range.

**Rejected:** a YAML layer milestone first (the decoding differences with kubectl are
real, but rarer in written manifests than these values); more reliability rules across
objects (KL3006 to KL3008 shipped in M10 on 2026-12-29, and their noise on real
repositories is not known yet); folding every known gap into this milestone (the CLI,
editor and release gaps fit milestones about those areas).

- [x] KL1106 for a pod's `dnsPolicy` and a container's `terminationMessagePolicy`,
  which the server checks against fixed sets (`clusterfirst` and `file` are rejected)
- [x] KL1013 for a request without a limit for a resource a node cannot overcommit
  (`requests: {nvidia.com/gpu: 1}` alone, `Limit must be set for non overcommitable
  resources`)
- [x] KL1013 for a container limit above the pod-level limit of the same resource
  (`must be less than or equal to pod limits of`), with its catalog row widened
- [x] KL1007 for a PersistentVolumeClaim or claim template that requests zero
  `storage` (`must be greater than zero`), with its catalog row widened from CPU and
  memory values
- [x] KL1007 for a LimitRange `maxLimitRequestRatio` below 1 (`ratio -2 is less than
  1`), with its catalog row widened
- [x] A rule for an annotation key that is not a qualified name, which the server
  rejects in `metadata.annotations` (a rule idea), with its catalog row and code
- [x] A rule for an `apiVersion` or `kind` that is not a string (`apiVersion: 1`), which
  kubectl cannot decode, and for a built-in kind written in the wrong case
  (`kind: configmap`)
- [x] KL1014 for a StatefulSet `updateStrategy.rollingUpdate.maxUnavailable` of 0, which
  a v1.38.0 server rejects and a v1.35.12 server creates, so the rule follows
  `--kubernetes-version`
- [x] KL1013 for the sums of the containers' resources: a pod-level request below the
  sum of the containers' requests (`must be greater than or equal to aggregate container
  requests of`), a pod-level huge pages limit below the sum of the containers' limits
  (`aggregate container limits of`), and a pod-level limit below that sum of requests
  when the pod sets no request, which then defaults to the sum (`spec.resources.requests:
  Invalid value: "6": must be less than or equal to cpu limit of 1`). A container
  without a request counts its limit. Found while building the item on container limits.
- [ ] KL1013 for the comparisons inside a LimitRange item, which a v1.38.0 server
  rejects: `min` above `max` (`min value 2 is greater than max value 1`), a `default` or
  `defaultRequest` above `max` or below `min`, a `defaultRequest` above `default`
  (`default request value 4 is greater than default limit value 3`), a
  `maxLimitRequestRatio` above `max` divided by `min` (`ratio 8 is greater than max/min
  = 4.000000`), and a `default` different from `defaultRequest` for a resource a node
  cannot overcommit (`must equal to defaultRequest value`). Found while building the
  item on `maxLimitRequestRatio`.

## M12: kubelint reads the YAML as kubectl does (target: 2027-02-28)

The YAML layer's known gaps, where kubelint reads a file differently from kubectl, each
item checked against what kubectl sends (`kubectl apply --dry-run=server -o json`) or
refuses.

**Why:** with M11 the rules cover the server rejections that M11 lists, and the largest
source of wrong answers left is the step before: when kubelint and kubectl read the
same text as different objects, several rules can be wrong at once (KL0002, KL1005,
KL1010, KL1015 and KL1101 all misread typed keys today). These gaps are recorded in
detail, and each can be checked against kubectl the same way the rules are checked
against the server.

**Rejected:** a milestone of CLI and output gaps first (they change no rule's verdict on
an object, although some change which files are linted and the exit code); more
reliability rules across objects (KL3006 to KL3008 still have no measured noise on real
repositories); a real-world validation pass as a milestone of its own (it is the last
item here instead).

- [ ] Mapping keys typed as kubectl types them (`yes` and `on` as `"true"`, `01` as
  `"1"`, floats as 32-bit decimals), shared by KL0002, KL1005, KL1010, KL1015 and
  KL1101, with the null and unsigned 64-bit keys kubectl refuses reported as KL0001
- [ ] Floats as kubectl reads them: a float out of range is a string, and a plain
  `.inf` or `.nan` is KL0001, since kubectl refuses the file
- [ ] KL0001 for the YAML kubectl refuses and kubelint accepts: complex keys, a `%YAML
  1.3` directive, invalid `!!binary`, a `!!timestamp` that is not a date, `<<: *list`, an
  alias inside its own anchor, and a tab after a block `-` or a `? key` line
- [ ] Tags read as kubectl reads them where a flow indicator follows (`{k: !!str}`,
  `[!!int, 3]`)
- [ ] Positions that match the file: after a byte order mark, with CR-only line endings
  and after a directive with non-ASCII text
- [ ] A real-world validation pass over public repositories with the rules from M7 on,
  each false positive fixed or recorded

## Known gaps

Small problems found along the way. Fix one when it fits a milestone, or schedule it.

- Positions in a UTF-16 file, or after a sequence KL0004 reports, are offsets into the
  decoded text, so JSON `offset` and byte columns do not match the file's bytes there.
  `--diff` on a UTF-16 file prints a UTF-8 diff, which `patch` cannot apply to the file.
- The engine keeps an unsafe fix that adds a line to an anchored mapping whose last line
  ends in a comment or a space, although an alias reuses the mapping. The line goes in
  after the comment, past the end of the anchored range (`architecture.md`, "Aliases and
  merge keys"). KL2002's and KL2009's fixes then change every copy, which can break a
  Windows pod.
- KL0002 does not check the `items` wrapper of a `kind: List`.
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

- No rule checks the values of a node affinity's `matchFields`, which must be DNS
  subdomains for `metadata.name`. Nor does any rule report a key that a pod affinity
  term or topology spread constraint lists in both `matchLabelKeys` and its
  `labelSelector`, or in both `matchLabelKeys` and `mismatchLabelKeys`, or these lists
  without a `labelSelector`, which v1.38.0 rejects (`exists in both`, `must not be
  specified when labelSelector is not set`).
- KL1010 reports a null `topologyKey` of a pod affinity term but not a missing one, nor
  a preferred term written as `podAffinityTerm: ~`. v1.38.0 rejects all three with
  `topologyKey: Invalid value: ""`, and KL1103 does not report them either.

- KL0003 points every bad rule in a `kubelint/ignore` annotation at the whole value,
  not at the rule's own text, and says nothing about a list or mapping value or an
  annotation on a `kind: List` itself. A number or boolean value gets "not a rule code or
  name" without saying it must be a string, and `null` or `~` is reported although the
  API server accepts it. A list separated by spaces (`KL2001 KL3001`, `KL2001 -- reason`)
  gets the same message, with no hint that rules are separated by commas.

- KL1008 does not check the names of custom resources, which the server checks as DNS
  subdomains: a manifest does not say whether a kind is a custom resource, an aggregated
  API or a configuration file (decision in `rules/README.md`). The end to end check
  defines the `example.com` kinds, so the KL1008 case with such a name carries
  `# e2e-skip` for this reason.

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
  instead of adding the rule to it.
  Where a comment would not work (a line inside a scalar of several lines) no comment is
  offered, and nothing else silences that one line.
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
- The weekly release workflow treats every change under `crates/` as code, so a change
  that touches only `crates/xtask` publishes a release with an unchanged binary.
- The `vscode` job failed once (#239, 2026-12-21) in "applies every safe fix with
  source.fixAll.kubelint" on VS Code 1.151.1: `vscode.executeCodeActionProvider` with
  the `source.fixAll` kind returned no action, although KL1009's diagnostic was there.
  It passed on the re-run, on `main`, and three times out of three locally, so the race
  behind it is not found yet.

### YAML layer

- `saphyr-parser` stops flow collections nested deeper than 255 levels, so kubelint
  reports KL0001 on flow nesting from 256 to 9,999 levels that kubectl accepts. That
  error gets the "fix the YAML syntax" help, not the one for the alias and nesting limits.
- A float out of range (`1e400`) is read as a number where kubectl keeps a string. KL1102
  reports it (`data: {k: 1e400}`), although the server accepts it, and KL0001 misses it
  under `!!float`, which kubectl refuses.
- An alias to an anchor in another document is read as null, with no finding.
- An alias keeps the range of its anchor, so a finding on an aliased node points at the
  anchor: KL1103 reports a container written as `- *base` at the `&base` mapping, and a
  suppression comment next to the alias does not apply. The rules that use `entry_range`
  point at the key of the alias instead.
- A block scalar's range ends at the next token, so a finding on it highlights the
  lines after it.
- CR-only line endings put every position on line 1, and a UTF-8 byte order mark counts
  as a column.
- KL0001 misses YAML that kubectl refuses: a complex key (`data: {? [a, b] : c}`,
  "invalid map key"), a `%YAML 1.3` directive, invalid `!!binary` base64, a `!!timestamp`
  that is not a date, a `<<` whose value is an alias to a list (`<<: *list`), and an alias
  inside its own anchor (`a: &a {b: *a}`). In a file with an unclosed flow mapping
  followed by an unclosed quote in a later document, it reports only the quote.
- kubelint ends a tag at a flow indicator. kubectl refuses a `}` there (`{k: !!str}`),
  which KL0001 misses, and takes a `,`, `[` or `]` as part of the tag, so it reads
  `[!!int, 3]` as the list `["3"]`, where KL0001 reports an empty `!!int`.
- Mapping keys are read as written, but kubectl types them like values: `yes`, `y`, `on`
  and `true` become the key `"true"`, `1` and `01` become `"1"`, and a float key becomes a
  32-bit decimal (`2.718281828459045` becomes `"2.7182817"`). Of keys that collide this
  way, kubectl keeps the last one without a word, and KL0002 misses it. KL0002 also
  reports `yes` next to `"yes"` or `!!str yes`, which are two keys for kubectl. KL1010
  reports label keys the server accepts (`.5` and `+1` arrive as `"0.5"` and `"1"`) and
  misses `1e20` (`"1e+20"`, rejected). KL1005 reports a selector `on: a` against a
  template label `"true": a`, which the server accepts. KL1101 names a key such as `on`
  as written (`spec.on`), where the server says `spec.true`, and may suggest a field for
  it. A null key (`~`) or a key in the unsigned 64-bit range makes kubectl refuse the
  document, with no finding.
- KL1015 skips an annotation key that YAML reads as a float, which kubectl sends as a
  32-bit decimal (`1e20` arrives as `"1e+20"`, which the server rejects).
- A plain `.inf` or `.nan` anywhere makes kubectl refuse the file (`json: unsupported
  value: +Inf`), with no finding except where a rule reads the value as a number
  (KL1007, KL1009, KL1010).
- A tab right after a block `-`, or after the `:` of a `? key` line, is accepted although
  kubectl refuses the file ("found character that cannot start any token").
- After a directive line with non-ASCII text (`%FOO é`), every position is too far to the
  right, because `saphyr-parser` counts the bytes of a directive as characters. A `\'`
  or a tab after a `:` in a document after one is reported as KL0001.
- After each document that does not parse, the builder maps the character indices of the
  whole rest of the file, so 20,000 small broken documents in one file with non-ASCII
  text take 3 seconds.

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
- No rule reports text that is not a time in a time field (`creationTimestamp: "2024"`
  or `!!str 2024`), which the server rejects.
- KL1005 passes a selector that `kubectl apply` and `kubectl create` both reject, for
  different expressions: `Exists` and `DoesNotExist` on template labels set to null
  (apply drops them, create keeps them as `""`).
- Rules read the base64 text of a `!!binary` value, not the bytes it decodes to. So KL1107
  passes one in a `byte` field (`data: {a: !!binary aGVsbG8=}`): kubectl decodes the tag
  and sends the bytes `hello`, which v1.34.13 and v1.37.4 servers reject with
  `illegal base64 data at input byte 4`.
- KL1103 passes a `containerPort: 0`, which a v1.37.4 server answers with `Required
  value`. The rule checks empty strings and lists, not a zero number. It reports a
  missing `spec` only for kinds in `BuiltinKind`, while a v1.34.13 server also rejects
  a CertificateSigningRequest, APIService, ValidatingAdmissionPolicy,
  ValidatingAdmissionPolicyBinding, IPAddress, ServiceCIDR, FlowSchema or
  PriorityLevelConfiguration without one.
- KL1106's help for a Service `externalTrafficPolicy` on a Service that is not
  reachable from outside the cluster (ClusterIP without `externalIPs`), or an
  `ipFamilyPolicy` on an ExternalName Service, suggests a value that the server also
  rejects (`may only be set for externally-accessible services`, `may not be set for
  ExternalName services`). The finding is right, the help should say to remove the
  field.
- KL1104 follows the deprecation guide, which lists only versions a default server
  served. Older removals of alpha versions (`batch/v2alpha1` `CronJob`,
  `settings.k8s.io/v1alpha1` `PodPreset`) and `apps/v1beta1` and `apps/v1beta2`
  `ControllerRevision` are not reported. Nothing reports a removed version written with
  a kind it never served (`apps/v1beta2` `Ingress`), which kubectl cannot look up either.
- KL1105's `certificates.k8s.io/v1alpha1` `ClusterTrustBundle` row (1.35 and 1.36) is
  checked against the upstream lifecycle files only: a feature gate that is off by
  default hides it from the end to end server, even with `--runtime-config api/all=true`.
  The rows deprecated in 1.37 (`admissionregistration.k8s.io/v1beta1`,
  `certificates.k8s.io/v1beta1` and `storagemigration.k8s.io/v1beta1`) are served with a
  warning on 1.37 but have no fixture case.
- Importing a new Kubernetes version fails a test until the alpha and beta kinds it
  removed are in KL1104's `PRERELEASE_REMOVED`, but nothing flags a new deprecation for
  KL1105's `PRERELEASE_DEPRECATED`: read the `zz_generated.prerelease-lifecycle.go` files
  of the new tag by hand.
- KL1104 says the fields changed for every alpha or beta version removed by 1.35
  (`certificates.k8s.io/v1alpha1` `PodCertificateRequest`, `storage.k8s.io/v1alpha1`
  `VolumeAttributesClass`, `storagemigration.k8s.io/v1alpha1`
  `StorageVersionMigration`), as no embedded schema has the removed definition to
  compare (`architecture.md`). `PodCertificateRequest` kept its fields in `v1beta1`.
- KL1104 and KL1105 check the items of a `kind: List` but not those of a typed list:
  a `kind: EndpointsList` with a `v1` `Endpoints` item gets no finding, although the
  server warns about it.
- KL1101 suggests nothing for two swapped letters (`tpye` for `type`), because the edit
  distance counts a swap as two edits, and a four letter key allows one.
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
- No rule checks the total size of an object's annotations, which the server limits to
  256 KiB (`TotalAnnotationSizeLimitB` in `k8s.io/apimachinery/pkg/api/validation`).
- KL1011 passes a repeated env name made of spaces (`" "`), which the server warns about
  (`hides previous definition`), marked in the end to end check.
- KL1013 skips a pod-level huge pages request without a limit whenever a container
  sets that limit, as a 1.37 or 1.38 Pod gets it from its containers. A 1.35 or 1.36
  server rejects such a Pod, and a 1.38 server rejects such a Deployment pod template
  (`Limit must be set for non overcommitable resources`). A rule for it must follow the
  version and the kind.
- KL3005, which is off by default, asks for 2 or more `replicas` on a workload whose
  `replicas: 1` KL3008 asks to remove.
- KL1008 is silent on a `metadata.namespace` made of spaces, which the server answers
  with NotFound.
- KL3003 is silent on image references the server accepts but no registry serves
  (`nginx:`, `:1.0`, `Nginx:1.0`, `nginx::1`, a short digest) and on the ones the server
  rejects (an empty image, leading or trailing whitespace).
- `docs/rules/README.md` says Kubernetes expands `$(VAR)` only in `command`, `args` and
  `env`; the kubelet also expands it in `volumeMounts[].subPathExpr`.
- The "Use instead" examples of KL3001 and KL3002 each get the other rule's warning.
- KL1005 skips a pod template without `spec`. KL1007 misses PersistentVolume capacity,
  generic ephemeral volume claim templates and autoscaler targets. KL3005 misses `1.0`
  and `1.`. KL3003 reports `nginx/`, `/nginx` and `a/b/` as unpinned. KL2008
  reports values that are file paths (`GOOGLE_APPLICATION_CREDENTIALS`) and misses the
  suffixes `PASS`, `PWD` and `PASSPHRASE`. KL2005 never reports a runtime socket, even
  when KL2007 is off.
- Some rule explanation examples are not complete objects. An explanation is right only
  once its examples ran against the API server or in a container.

- KL2017 puts the raw `procMount` value into its message, so a block scalar
  (`procMount: |` then `Unmasked`) prints a message broken over two lines. KL2022
  escapes the value (`escape_debug`), and KL2017 and KL2021 could do the same.
- KL1106 does not check `cgroupOptions.mountMode`, which a 1.38 server with the
  `CgroupOptions` gate rejects outside `ReadOnly` and `ReadWrite` (`Unsupported
  value`). KL2022 reports such values as Pod Security findings instead.

- KL2006 reads `capabilities.add` items with `Node::as_str`, which also returns the text
  of a number or boolean, so `add: [SYS_ADMIN, 1]` gets two KL2006 findings (`1` is
  one), although the server rejects the object while decoding (`cannot unmarshal
  number`) and never runs Pod Security. KL2019 skips such a list (`string_value`), and
  KL2006 could do the same.
- No rule reports an int-or-string `maxSurge` or `maxUnavailable` that is not a valid
  percentage (`"0.0%"`, `" 0"`, `""`, `"abc"`), which the server rejects (`a valid
  percent string must be a numeric string followed by an ending '%'`). KL1014 reads only
  whole zeros, so it is also silent when the server counts such a value as 0.
- KL1013 reads only the written values of a pod template. The server fills in a Pod's
  missing requests (a container's from its limit, the pod's from the containers') but not
  a template's, so it creates a Deployment whose Pods it then rejects, and the rule is
  silent about it.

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
  thousands of findings share one long line. So is human output, which renders the whole
  line for each finding: 1,600 Pods in a `kind: List` on one line take 4.5 seconds,
  against 0.7 seconds in JSON.
- Human output counts columns in characters, which the docs do not say.
- The error for a repeated `[lint.severity]` rule never names the other key.

### Releases and CI integration

- `cargo install --git` builds with the user's default toolchain, not the pinned one.
- The Action's SARIF mode prints nothing and fails the step when there are findings,
  fails on an output path in a missing directory, and leaves an empty file on exit code
  2. Its `args` take quotes and globs literally, a `version` without `v` gives a bare
  404, and CI never runs the path where a tag pins the version, or the PowerShell one
  for a Windows without `tar.exe`.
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

- Non-string values in `ConfigMap.data` and in annotations.
- An alpha or beta group version that a default API server does not serve (the 1.35
  OpenAPI documents list `certificates.k8s.io/v1alpha1` `ClusterTrustBundle`, and a
  default 1.35 server answers `no matches for kind`). The schema validator checks such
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
- Distribution through Krew, or through Open VSX for VSCodium and Cursor (needs accounts).
