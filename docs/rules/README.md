# Rule catalog

This table is the single place where rule codes are allocated. Before implementing a rule,
find it here. Before inventing a new rule, add a row here first (status `planned`) in the
same PR or an earlier one. Codes and names are permanent once a release ships them (see
[Codes and names](#codes-and-names)).

Each rule has a documentation page, `docs/rules/<CODE>.md` (for example
[`KL2001.md`](KL2001.md)). The pages are generated from the rules with
`cargo xtask gen-rule-docs` and hold the same text as `kubelint rule <CODE>`, plus the
[signal flag](../brand.md) of the rule's severity. Edit the rule's `.md` explanation,
never the page.

**Columns.** *Default* is whether the rule is enabled with zero configuration. *Severity*
is the default severity. *Milestone* is the roadmap milestone that ships it.

## Codes and names

- Every rule has a **code**, `KL` and four digits, and a **name** in kebab-case that
  describes the problem (`privileged-container`, not `check-privileged`). Both work
  everywhere a rule can be named, and the output shows both.
- The first digit is the **category** (table below). Selecting `KL2` or `security`
  selects the category's default rules.
- Codes are allocated only in this file and never reused. A released rule is never
  renamed. A rule that must go is deprecated first: it keeps working and warns for at
  least one minor release, and its code stays reserved.
- A rule ships **enabled by default** only if it is high-signal on real-world
  manifests. Opinionated or context-dependent rules ship disabled.

**Why both:** users name rules in configuration, suppression comments and CI dashboards,
and those references must stay valid and readable across releases.

**Rejected:**

- Names only (ESLint, kube-linter). Readable, but long in suppression comments and hard
  to sort or group.
- Codes only (older Pylint). Compact, but opaque.

## Code ranges

| Range | Category | Meaning |
| --- | --- | --- |
| `KL0xxx` | `syntax` | The file is not valid YAML or not parseable as intended. |
| `KL1xxx` | `correctness` | The Kubernetes API server would reject the object, or it cannot work as written. `KL11xx` is reserved for schema validation (M4). |
| `KL2xxx` | `security` | Valid, but weakens the security of the cluster or workload. |
| `KL3xxx` | `reliability` | Valid and safe, but likely to cause outages or unpredictable behavior. |

## Syntax

| Code | Name | Default | Severity | Status | Milestone | What it catches |
| --- | --- | --- | --- | --- | --- | --- |
| KL0001 | `invalid-yaml` | on (cannot be disabled) | error | implemented | M1 | The file cannot be parsed as YAML. |
| KL0002 | `duplicate-key` | on | error | implemented | M2 | The same key appears twice in one mapping; `kubectl` keeps the last one without a warning. |
| KL0003 | `invalid-suppression` | on | warning | implemented | M2 | A `# kubelint-disable-...` comment or a `kubelint/ignore` annotation names an unknown rule, names KL0001 (which cannot be suppressed) or names no rule, so it silences nothing. |
| KL0004 | `invalid-encoding` | on | error | implemented | M6 | Bytes that do not decode as UTF-8, or as UTF-16 after its byte order mark, which kubectl reads as U+FFFD. |

## Correctness

| Code | Name | Default | Severity | Status | Milestone | What it catches |
| --- | --- | --- | --- | --- | --- | --- |
| KL1001 | `missing-api-version` | on | error | implemented | M1 | Object has no `apiVersion`, or an empty one. |
| KL1002 | `missing-kind` | on | error | implemented | M1 | Object has no `kind`, or an empty one. |
| KL1003 | `missing-object-name` | on | error | implemented | M2 | No `metadata.name` (and no `metadata.generateName`). |
| KL1004 | `duplicate-object` | on | error | implemented | M2 | The same kind/namespace/name is defined more than once in one file. |
| KL1005 | `selector-mismatch` | on | error | implemented | M2 | A workload's `spec.selector` does not match its pod template labels. |
| KL1006 | `duplicate-container-name` | on | error | implemented | M2 | Two containers (including init containers) in one pod share a name. |
| KL1007 | `invalid-resource-quantity` | on | error | implemented | M2 | A CPU, memory or storage value that the server rejects: one it cannot parse, like `512mb` or `0.5cores`, a negative one, like `cpu: -1`, a claim's zero `storage` request, or a limit range `maxLimitRequestRatio` below 1. |
| KL1008 | `invalid-object-name` | on | error | implemented | M2 | `metadata.name` or `metadata.generateName` is not valid for its built-in kind (DNS-1123 subdomain or label, DNS-1035 for Services before 1.36, path segment for RBAC, PodDisruptionBudget and CertificateSigningRequest, a canonical IP address for IPAddress, `<group>.<resource>` for StorageVersion, a ConfigMap key for LeaseCandidate, `<spec.version>.<spec.group>` for APIService and the signer as a prefix for ClusterTrustBundle, with the CronJob and Job length limits), or `metadata.namespace` is not a valid namespace name. |
| KL1009 | `non-string-env-value` | on | error | implemented | M2 | An env var `value` that YAML reads as a number or boolean (`8080`, `yes`, `true`). |
| KL1010 | `invalid-label` | on | error | implemented | M2 | A label key or value that breaks Kubernetes' label syntax, or a label value that YAML reads as a number or boolean. |
| KL1011 | `duplicate-env-name` | on | warning | implemented | M2 | The same env var name is set twice in one container; only the last one wins. |
| KL1012 | `empty-selector` | on | error | implemented | M6 | A Deployment, ReplicaSet, DaemonSet or StatefulSet whose `spec.selector` has no labels and no expressions. |
| KL1013 | `request-limit-mismatch` | on | error | implemented | M10 | A container or pod-level request above its limit for the same resource, or different from it or without one for a resource a node cannot overcommit (an extended resource or huge pages), a container limit above the pod-level limit, a pod-level request or huge pages limit below what the containers add up to, and LimitRange values out of order (`min` above `max`, a default outside them, a ratio above `max` divided by `min`). |
| KL1014 | `zero-surge-and-unavailable` | on | error | implemented | M10 | A Deployment or DaemonSet rolling update whose `maxSurge` and `maxUnavailable` are both 0 or `0%`, counting a DaemonSet's default `maxSurge` of 0, and from Kubernetes 1.37 a StatefulSet rolling update whose `maxUnavailable` is 0. |
| KL1015 | `invalid-annotation-key` | on | error | implemented | M11 | An annotation key in `metadata.annotations` or a pod template's that is not a qualified name (`build date`, `a/b/c`, a name over 63 characters), checked in lowercase as the server does. |
| KL1016 | `invalid-type-field` | on | error | implemented | M11 | An `apiVersion` or `kind` that is not a string (`apiVersion: 1`, `kind: yes`), which kubectl cannot read, or a built-in kind in the wrong case (`kind: configmap`). |
| KL1101 | `unknown-field` | on | error | implemented | M4 | A field that does not exist in the schema, with a "did you mean" suggestion. |
| KL1102 | `invalid-field-type` | on | error | implemented | M4 | A value of the wrong type (string where an integer is expected, and so on). |
| KL1103 | `missing-required-field` | on | error | implemented | M4 | A field the Kubernetes API server requires is absent or empty. |
| KL1104 | `removed-api-version` | on | error | implemented | M4 | An `apiVersion` removed in the target Kubernetes version, with its replacement. |
| KL1105 | `deprecated-api-version` | on | warning | implemented | M4 | An `apiVersion` or kind deprecated in the target Kubernetes version. |
| KL1106 | `invalid-enum-value` | on | error | implemented | M4 | A value outside a field's allowed set (for example `imagePullPolicy: Sometimes`). |
| KL1107 | `invalid-base64` | on | error | implemented | M7 | A value that is not valid base64 in a field that holds base64 (Secret `data`, ConfigMap `binaryData`, `caBundle`). |

KL1004 compares the objects of one file, never objects in different files.

**Why:** repositories keep variants of the same object in separate files and
directories (a Kustomize base next to plain manifests, one directory per environment,
alternative examples), and only one of them is applied. On four public repositories
(956 objects), all 209 findings across files were such variants, and none was a bug.

**Rejected:** comparing every linted file (reports every overlay and environment);
comparing the files of one directory (65 of those findings were variants side by side
in one directory, such as `pod-nginx.yaml` and `pod-nginx-specific-node.yaml`).

KL1005 reports a requirement only when the template fails it as `kubectl create` stores
a null label (an empty value) and as `kubectl apply` stores it (the key is dropped). A
null selector value in `matchLabels` is never reported.

**Why:** the two commands disagree about a null, and the rule stays silent where they
disagree. A null selector value matches under `apply` and is empty under `create`; a
null template label is an empty value under `create` and absent under `apply`. Both
agree that a quoted `"null"` is text and that `null` in `values` is an empty value.

**Rejected:** comparing the text of a null (reports `null` against `""`, which both
commands accept, and misses `"null"` against `null`, which both reject); treating a null
as an empty string only (reports a null selector against a non-empty label, which
`apply` accepts); reporting when either command rejects (reports manifests that one of
them accepts).

Known costs: the cases where the commands split are silent: `values: [null]` or `[""]`
in an `In` expression against a null template label, a selector `k: ""` against `k:`,
`NotIn [null]` or `DoesNotExist` against `k: null`, a selector `k: null` against no
label, `"null"` or `x`. On 1242 generated cases, 140 that `apply` rejects and `create`
accepts and 106 that `create` rejects and `apply` accepts were reported before and are
silent now.

KL1004 and KL1008 know the scope of every built-in kind
(`docs/architecture.md`, "Object scope"). On a cluster-scoped kind (Namespace,
ClusterRole, Node, RuntimeClass and so on) the written `metadata.namespace` is not part
of the identity and is not checked. On any other kind, such as a custom resource, it
stays as written.

**Why:** the API server ignores the namespace of a cluster-scoped object, so two
ClusterRoles that differ only in `namespace` are one object. A custom resource's scope
is in its CustomResourceDefinition, which kubelint does not read.

**Rejected:** treating unknown kinds as cluster-scoped (it misses real duplicates and bad
namespaces on custom resources, which are mostly namespaced); reading the scope from a
CRD in the same file (a CRD is usually applied from another file).

KL1008 checks the names of built-in kinds only: the kinds of `BuiltinKind` and the
other built-in kinds whose name rule a server was seen to apply (`name_syntax`,
`docs/architecture.md`, "Name syntax"). The names of every other kind, custom resources
included, are not checked.

**Why:** the server checks the name of every custom resource as a DNS-1123 subdomain,
but nothing in a manifest says that a kind is a custom resource. A group that the
embedded schemas lack can also be served by an aggregated API server, whose own code
decides its name rules (OpenShift's groups are), or be a configuration file that never
reaches a server (a `kustomize.config.k8s.io` Kustomization, an `audit.k8s.io` Policy, a
Kptfile). A trial of that heuristic reported each of these configuration files, among
them a Kustomization named `My_Overlay` that `kubectl apply -k` accepts.

**Rejected:** treating every kind in a group with a dot that the embedded schemas lack
as a custom resource (the false positives above); a list of groups to skip (it never
ends, as the list of configuration kinds in the decision below); checking only kinds
whose CustomResourceDefinition is in the linted files (a CRD is usually applied from
another repository, and KL1004 rejects reading the scope from one for the same reason).

KL1008 checks a `metadata.generateName` with the name's format, as a prefix that may end
with `-`. When the object has no `name`, it also checks the name the server generates
(the first 58 characters of the prefix and 5 more) and gives a CronJob prefix at most 47
characters. It follows `--kubernetes-version` where the server's answer changed: a
Service name or prefix is a DNS-1035 label before 1.36 and a DNS-1123 label from 1.36
(the `RelaxedServiceNameValidation` gate). A ReplicationController prefix is not checked
when `name` is set, as no server of the window checks it then. The `generateName` of an
IPAddress, StorageVersion or LeaseCandidate is checked with the name's own format, with
no `-` masked, because their name functions ignore the prefix flag. Without a `name`,
the name generated from a StorageVersion or LeaseCandidate prefix is checked too, while
an IPAddress takes its `generateName` as the name unchanged (`noopNameGenerator`, seen
on v1.35.12 and v1.38.0). An APIService prefix must equal the required name, so it is
always reported without a `name`. A ClusterTrustBundle prefix keeps the signer as it is
and checks the rest as a DNS subdomain prefix, as `ValidateClusterTrustBundleName` does.

**Why:** without a `name`, every create validates the generated name. With a `name`, the
server validates only the prefix characters and length of the prefix. Following the
selected version keeps both the false positive on new servers and the miss on old ones
away.

**Rejected:** checking a Service name as DNS-1035 on every version (a false positive on
1.36 and later, the default); staying silent where versions differ (a miss on 1.35);
checking the generated name and the CronJob limit when `name` is set (the server accepts
`a.-` and a 60 character CronJob prefix then).

KL1008 and KL1010 skip a name, `generateName`, namespace, label key or label value with a
template placeholder: `{{`, or `$` followed by `{`, `(`, a letter or `_`.

**Why:** manifests kept as templates for tools other than Helm (envsubst, Jinja,
shell scripts) are linted as they are. A placeholder makes the value invalid only
until it is rendered, and the conventions say a rule that cannot decide stays silent.

**Rejected:** reporting placeholders (every templated name becomes an error); skipping
the whole object (hides findings that do not depend on the placeholder).

Known costs: the literal text around a placeholder is not checked either
(`My_App-{{x}}` is silent although no rendering fixes it), and a `$NAME` in a manifest
that no tool renders is silent too, although Kubernetes expands `$(VAR)` only in
`command`, `args` and `env`, never in metadata.

A document with no `metadata` key is more likely a configuration file than an object, so
KL1001 reports its missing `apiVersion` only when its `kind` is a built-in kind, KL1002
does not report its missing `kind`, and KL1003 reports its missing name only when its
`kind` is a built-in kind. A field written with an empty value (`kind:`) and an item of a
`kind: List` are reported as before.

**Why:** on public repositories, KL1001 reported a Kustomize `kustomization.yaml` (it has
`kind` and no `apiVersion`, and `kubectl kustomize` accepts it) and KL1002 reported a Helm
repository `index.yaml` (it has `apiVersion` and no `kind`). Neither is a Kubernetes
object, and `kubelint check .` is meant to skip YAML that is not Kubernetes. A manifest
that forgot `kind` nearly always has `metadata`, so the missing `metadata` is the signal
that separates the two.

**Rejected:** a list of known non-Kubernetes kinds (`Kustomization`, `Component`,
`Config`, ...), which never ends and misses every tool kubelint has not heard of;
checking file names (`kustomization.yaml`, `index.yaml`), which misses the same files
under other names, such as a chart description kept in another directory.

Known costs: a document that has neither `metadata` nor one of the two type fields is
silent unless its `kind` is a built-in kind written exactly (`kind: deployment` with no
`apiVersion`, or `apiVersion: apps/v1` with only a `spec`), although kubectl refuses it.
A `kustomization.yaml` that has `metadata` and no `apiVersion` is still reported.

KL1013 compares a pod's pod-level requests with its containers' requests added up, and
fills in missing requests the way the server does only for a Pod: a container's
request from its limit, and the pod's CPU or memory request from the containers'. In a
pod template it reads the written values only.

**Why:** the server fills in those requests when it creates a Pod, and not when it
creates a Deployment or any other object with a pod template. A v1.38.0 server rejects a
Pod whose containers set only `limits: {cpu: "1"}` twice under a pod-level
`requests: {cpu: "1"}`, and creates a Deployment with the same template. The rule
reports what the server rejects for the object written.

**Rejected:** filling in the requests of a template too (the server accepts the object,
so the end to end check could not confirm the finding, although each Pod the controller
creates from it would be rejected); not filling them in for a Pod either (misses
rejections that every version of the window makes).

Known costs: a Deployment whose Pods the server would reject once it fills in their
requests is silent (a known gap in `docs/roadmap.md`).

## Security

| Code | Name | Default | Severity | Status | Milestone | What it catches |
| --- | --- | --- | --- | --- | --- | --- |
| KL2001 | `privileged-container` | on | error | implemented | M2 | `securityContext.privileged: true`. |
| KL2002 | `privilege-escalation-allowed` | off | warning | implemented | M2 | `allowPrivilegeEscalation` is not set to `false`. |
| KL2003 | `run-as-root` | off | warning | implemented | M2 | The `restricted` checks `runAsNonRoot` and `runAsUser`: `runAsNonRoot` is not `true` or is `false`, or `runAsUser` is `0`, honoring pod-level defaults. |
| KL2004 | `host-namespace` | on | warning | implemented | M2 | `hostNetwork`, `hostPID` or `hostIPC` is enabled, or from 1.38 a container's `hostCgroupNamespace`. |
| KL2005 | `host-path-volume` | on | warning | implemented | M2 | A `hostPath` volume exposes the node's filesystem. |
| KL2006 | `dangerous-capability` | on | warning | implemented | M2 | Adds a Linux capability outside the `baseline` Pod Security Standard list, like `SYS_ADMIN`, `NET_ADMIN` or `ALL`. |
| KL2007 | `docker-socket-mount` | on | error | implemented | M2 | A `hostPath` volume mounts the container runtime socket (`docker.sock`, `containerd.sock`, `crio.sock`...). |
| KL2008 | `secret-in-env-literal` | on | warning | implemented | M2 | An env var whose name ends in a secret word (`PASSWORD`, `TOKEN`, `API_KEY`...) has a literal value instead of `valueFrom.secretKeyRef`. |
| KL2009 | `writable-root-filesystem` | off | warning | implemented | M2 | `readOnlyRootFilesystem` is not `true`. |
| KL2010 | `host-port` | on | warning | implemented | M6 | A container port sets a non-zero `hostPort`. |
| KL2011 | `unconfined-seccomp-profile` | on | warning | implemented | M6 | The pod or a container sets `seccompProfile.type` to a value other than `RuntimeDefault` or `Localhost` (that is, `Unconfined`). |
| KL2012 | `unconfined-apparmor-profile` | on | warning | implemented | M6 | The pod or a container sets `appArmorProfile.type` to a value other than `RuntimeDefault` or `Localhost`, or a `container.apparmor.security.beta.kubernetes.io/*` annotation is not empty, `runtime/default` or `localhost/*`. |
| KL2013 | `unsafe-sysctl` | on | warning | implemented | M6 | The pod sets a sysctl outside the `baseline` allowed list of the selected `--kubernetes-version`. |
| KL2014 | `custom-selinux-options` | on | warning | implemented | M6 | The pod or a container sets `seLinuxOptions.user` or `role`, or a `type` other than empty, `container_t`, `container_init_t`, `container_kvm_t` or `container_engine_t`. |
| KL2015 | `windows-host-process` | on | error | implemented | M6 | The pod or a container sets `windowsOptions.hostProcess: true`. |
| KL2016 | `probe-or-lifecycle-host` | on | warning | implemented | M6 | A liveness, readiness or startup probe, or a `postStart` or `preStop` handler, sets `httpGet.host` or `tcpSocket.host`. |
| KL2017 | `unmasked-proc-mount` | on | warning | implemented | M6 | A container sets `procMount` to a value other than `Default`, unless the pod sets `hostUsers: false`. |
| KL2018 | `missing-seccomp-profile` | off | warning | implemented | M9 | A container sets no `seccompProfile` and neither does its pod, in a Linux pod (the `restricted` check `seccompProfile_restricted`). |
| KL2019 | `unrestricted-capabilities` | off | warning | implemented | M9 | A container's `capabilities.drop` lacks `ALL`, or it adds a capability other than `NET_BIND_SERVICE` that `baseline` allows, in a Linux pod (the `restricted` check `capabilities_restricted`). |
| KL2020 | `restricted-volume-type` | off | warning | implemented | M9 | A volume of a type other than `configMap`, `csi`, `downwardAPI`, `emptyDir`, `ephemeral`, `image`, `persistentVolumeClaim`, `projected` and `secret`, except `hostPath` (the `restricted` check `restrictedVolumes`). |
| KL2021 | `user-namespace-proc-mount` | off | warning | implemented | M9 | A container sets `procMount` to a value other than `Default` in a pod with `hostUsers: false`, which KL2017 skips (the `restricted` check `procMount_restricted`). |
| KL2022 | `writable-cgroup-mount` | off | warning | implemented | M9 | From 1.38, a container sets `cgroupOptions.mountMode` to a value other than `ReadOnly` (the `restricted` check `cgroupOptions`). |

KL2002 `privilege-escalation-allowed` and KL2003 `run-as-root` ship off by default,
like KL2009 `writable-root-filesystem`. They check requirements of the `restricted` Pod
Security Standard, while the security rules that ship on check what the `baseline`
standard forbids. Select them by name or code (`--select KL2002` or `select` in
`kubelint.toml`) to turn them on.

**Why:** `baseline` findings are rare and serious (a privileged container, a host
mount), so each one is worth acting on. KL2002 and KL2003 fire on almost every container
that does not harden itself: on four public manifest collections (956 objects) KL2002
matched 415 times and KL2003 matched 426. A default that warns on nearly every object
trains users to ignore the tool, which the vision's low-noise pillar forbids. A team
that wants the `restricted` standard opts in, the same choice it makes on the cluster
with Pod Security Admission.

**Rejected:** shipping them on, which floods a first run; shipping only one of them on,
which splits one standard with no principled line between the two.

KL2003 `run-as-root` is the `restricted` Pod Security checks about root, `runAsNonRoot`
and `runAsUser`. It agrees with Pod Security admission on every manifest shape its
fixture and the audit cases cover, on Kubernetes 1.35 to 1.38. It reports a container
that does not set `runAsNonRoot: true` (a non-zero `runAsUser` alone is reported), an
explicit `runAsNonRoot: false` on the pod or a container, and `runAsUser: 0` on the pod
or a container (also spelled `0.0` or `0e0`, which the API server reads as 0), including
a pod-level value that every container overrides. Windows pods are checked like the
others, and a pod with `hostUsers: false` is skipped, as `restricted` accepts it on
every version of the window (since 1.35).

**Why:** the rule is off by default and documented as a `restricted` requirement, so a
user who turns it on expects it to agree with the cluster. The rule and the end to end
CI item then use one definition, and the cases the old rule passed (an explicit `false`
next to `runAsUser: 1000`, a pod `false` that a container overrides, a pod `runAsUser: 0`
that every container overrides, a Windows pod without `runAsNonRoot`) are rejected by
the server and now reported.

**Rejected:**

- Keeping "the container may run as root" and changing the catalog row and the end to
  end CI item to match. A non-zero `runAsUser` without `runAsNonRoot` runs as non-root,
  so this is the more precise question, but it answers a different one than the
  standard the rule's off-by-default choice rests on, and it would keep passing an
  explicit `runAsNonRoot: false` next to a non-zero `runAsUser`, a pod `false` that a
  container overrides, a pod `runAsUser: 0` that every container overrides and a Windows
  pod without `runAsNonRoot`, which the cluster rejects.
- Two rules, one per Pod Security check. It would split one standard over two codes and
  two selections, and both checks answer the same question for the user.

KL2002 `privilege-escalation-allowed` keeps skipping a privileged container and a
container that adds `CAP_SYS_ADMIN`, although `restricted` reports both as
`allowPrivilegeEscalation != false`.

**Why:** Kubernetes rejects `allowPrivilegeEscalation: false` next to either setting, so
KL2002's help could not be followed. KL2001 and KL2006 already report both containers,
with the fix that works (remove the setting).

**Rejected:** reporting them in KL2002 as well, which gives one container two findings
and one of them with an impossible fix.

KL2006 calls a capability dangerous when the `baseline` Pod Security Standard forbids
adding it.

**Why:** the list is maintained upstream, enforced by Pod Security Admission, and a
manifest that passes KL2006 also passes that admission check.

**Rejected:** a hand-picked list of the worst capabilities (`SYS_ADMIN`, `NET_ADMIN`,
`ALL`). Shorter, but it would pass manifests the cluster rejects.

KL2010 to KL2017 are one rule per `baseline` Pod Security check (`hostPorts`,
`seccompProfile_baseline`, `appArmorProfile`, `sysctls`, `seLinuxOptions`,
`windowsHostProcess`, `hostProbesAndHostLifecycle` and `procMount`). Each one reports
what its check forbids in the Pod Security admission source of v1.37.4
(`k8s.io/pod-security-admission/policy`), on the pod and on every init, regular and
ephemeral container. The `sysctls` check changes inside the window, and KL2013 follows
`--kubernetes-version`: 1.37 allows `net.ipv4.tcp_slow_start_after_idle` and
`net.ipv4.tcp_notsent_lowat` on top of the 1.32 list. `procMount` is allowed in a pod
with `hostUsers: false` on every version of the window (since 1.35). The
`seLinuxOptions` list last changed in 1.31 (`container_engine_t`). 1.38 adds a
container's `hostCgroupNamespace: true` to the `hostNamespaces` check, which KL2004
reports from 1.38. The other checks are the same on 1.35 to 1.38.
KL2015 is an error like KL2001: the Pod Security Standards page says a HostProcess
container "enables privileged access to the Windows host machine".

**Why:** each rule then turns off exactly one check with one code, as KL2004
(`hostNamespaces`) and KL2006 (`capabilities_baseline`) do, and each end to end check
matches the reason its check prints in a rejection: `hostPort`, `seccompProfile`,
`forbidden AppArmor profile` (or `profiles`), `forbidden sysctls`, `seLinuxOptions`,
`hostProcess`, `probe or lifecycle host` and `procMount`.

**Rejected:** one rule for all eight (a user who allows host ports must then lose the
sysctl and SELinux findings too); grouping by field (`securityContext` options in one
rule, ports and probes in another), which matches no check name and still mixes
unrelated reasons.

KL2004 reports a container's `hostCgroupNamespace: true` when the selected version is
1.38 or later, although a server whose `CgroupNamespacesSupport` gate is off (the
default in 1.38) drops the field and accepts the pod. With the gate on, a v1.38.0 server
keeps the field and Pod Security rejects the pod with `host namespaces (containers
"init", "shell" must not set hostCgroupNamespace=true)`.

**Why:** the manifest asks for the node's cgroup namespace, and the same manifest gets
it on a cluster that turns the gate on, with no warning from the server. Nobody writes
the field without wanting the host namespace, so the finding is not noise.

**Rejected:** staying silent until the gate is on by default (a cluster that enables it
early gets a host namespace kubelint never mentioned); reporting it for 1.35 to 1.37,
whose servers reject the unknown field (`strict decoding error: unknown field` on
v1.37.4), which KL1101 already reports there.

KL2010 skips every port of a pod spec with `hostNetwork: true`. Such a pod listens on
the node's network for every container port: in a Pod the API server sets each
`hostPort` to its `containerPort`, and validation requires a written `hostPort` to equal
it, so Pod Security admission names `hostPort` next to `host namespaces`.

**Why:** KL2004 already reports `hostNetwork`, and removing it removes both reasons.
A second finding on every port of such a pod adds no fix, and a node agent that is
allowed `hostNetwork` (silenced in KL2004) would still get one KL2010 finding per port.

**Rejected:** reporting each port of a `hostNetwork` pod, which repeats KL2004 on every
port; reporting only a written `hostPort` there, which reports `containerPort: 9100,
hostPort: 9100` but not `containerPort: 9100`, although both open the same port.

KL2018 is the first of the rules for the checks that the `restricted` standard adds to
`baseline` (M9 in `roadmap.md`): one rule per check of v1.38.0, off by default like
KL2002 and KL2003. KL2018 is `seccompProfile_restricted` without the part KL2011
reports: a container that sets no `seccompProfile`, in a pod that sets none and has no
`os` or `os.name: linux`. A null `seccompProfile` counts as none, as the server
decodes it. A pod profile of `Unconfined` is KL2011's finding, so its containers
without a profile of their own are not reported by KL2018.

**Why:** the check rejects a pod for an `Unconfined` profile and for a missing one with
the same reason, but the two need different fixes, and KL2011 already reports the first
on by default. Fixing KL2011's finding with its help (`RuntimeDefault` on the pod) also
gives every container a profile.

**Rejected:** reporting the containers of a pod whose profile is `Unconfined` too (two
findings for one wrong line, from two rules); one finding on the pod instead of one per
container (a pod whose containers set their own profiles needs nothing on the pod, and
the server names each container).

KL2019 is `capabilities_restricted` without the part KL2006 reports: a container whose
`capabilities.drop` does not include `ALL` (Pod Security compares the exact name, so
`all` does not count), and each added capability that `baseline` allows other than
`NET_BIND_SERVICE`. An added capability that `baseline` forbids stays KL2006's finding.
Only a Linux pod is checked, one with no `os` or `os.name: linux`, and a
`securityContext`, `capabilities` or `drop` that is a template placeholder or a schema
problem is skipped.

**Why:** at the `restricted` level the check replaces `capabilities_baseline`, so a
`SYS_ADMIN` that KL2006 reports is rejected under the `restricted` reason too. Reporting
it in both rules would give one line two findings, and KL2006 is on by default.

**Rejected:** two rules, one for `drop` and one for `add` (Pod Security gives both one
reason, `unrestricted capabilities`, and a team that allows one usually allows the
other); one finding per container for both problems (the `add` items each need their
own fix, and the `drop` finding points where `ALL` goes).

KL2020 is `restrictedVolumes` without `hostPath`, which KL2005 reports: each volume
that sets one of the 20 other types the check names (`nfs`, `gitRepo`,
`awsElasticBlockStore`...) and no allowed type, in any pod, Windows included. A type
with a null value is no type (the server makes such a volume an `emptyDir`), and a type
whose value is not a mapping is a template placeholder or a schema problem, so neither
is reported. The finding points at the type's key.

**Why:** at the `restricted` level the check replaces `hostPathVolumes`, so a
`hostPath` is rejected under the `restricted` reason too. Reporting it in both rules
would give one line two findings, and KL2005 is on by default.

**Rejected:** reporting every volume whose type is not in the allowed list, whatever
its key (a misspelled type is KL1101's finding: kubectl's default strict validation
rejects it, and without it the server drops the field and makes the volume an
`emptyDir`); one finding per pod listing every volume (each volume needs its own
change).

KL2021 is `procMount_restricted` without the part KL2017 reports: a `procMount` other
than `Default` in a pod with `hostUsers: false`. Both rules read `procMount` the same
way (`proc_mounts` in `security/mod.rs`), skip a Windows pod, and skip a `hostUsers`
that is not a boolean. The check exists from 1.35, the oldest version of the window, so
the rule does not depend on `--kubernetes-version`.

**Why:** at the `restricted` level the check replaces `procMount`, so a pod without its
own user namespace is rejected under the same reason. Splitting on `hostUsers` gives
each `procMount` one finding, from KL2017 when `baseline` already forbids it and from
KL2021 when only `restricted` does.

**Rejected:** a `restricted` option on KL2017 (rules have no options, and a code turns
off exactly one check); reporting every `Unmasked` in KL2021 as well (two findings for
one line when both rules are on).

KL2022 is the `restricted` check `cgroupOptions`: a container or init container
`securityContext.cgroupOptions.mountMode` other than `ReadOnly`. Only `ReadWrite`
passes validation, but like KL2017 the rule also reports the other values, which the
server rejects first (`Unsupported value`), and like KL2017 it skips an empty value. It
reports nothing when the selected version is older than 1.38, where the field does not
exist and KL1101 reports it, and it skips an ephemeral container and a Windows pod,
where validation forbids the field. The field needs the alpha `CgroupOptions` gate, so
its reported end to end cases carry `# e2e-skip`.

**Why:** a cluster that turns the gate on and enforces `restricted` rejects such a pod,
and the rule costs nothing where the field is never written.

**Rejected:** waiting until the gate is on by default (a team that tries the alpha
today gets no warning, and the check already exists in Pod Security); reporting the
field on 1.35 to 1.37 (KL1101 already reports it as unknown).

KL2008 looks only at the end of an env var name (`DB_PASSWORD`, `GITHUB_TOKEN`,
`AWS_SECRET_ACCESS_KEY`).

**Why:** a secret word in the middle usually names something about the secret, not
the secret itself (`TOKEN_URL`, `PASSWORD_FILE`, `AWS_ACCESS_KEY_ID`). Matching the end
keeps the rule low noise.

**Rejected:** matching a secret word anywhere in the name (reports file paths and
URLs); a list of known names (misses every name it does not list).

KL2008 also skips a value that is a switch (`0`, `1`, `true`, `false`, `yes`, `no`,
`on`, `off`, in any case).

**Why:** names like `MYSQL_ALLOW_EMPTY_PASSWORD` end in a secret word but hold a
switch. A password that is one of these words (`DB_PASSWORD: "true"`) protects
nothing, so skipping it costs less than reporting every switch.

**Rejected:** a list of switch name prefixes (`ALLOW_`, `ENABLE_`, `REQUIRE_`), which
misses `MYSQL_RANDOM_ROOT_PASSWORD` and every prefix it does not list.

## Reliability

| Code | Name | Default | Severity | Status | Milestone | What it catches |
| --- | --- | --- | --- | --- | --- | --- |
| KL3001 | `missing-memory-limit` | on | warning | implemented | M2 | A container has no `resources.limits.memory`. |
| KL3002 | `missing-resource-requests` | on | warning | implemented | M2 | A container has no CPU or memory `requests`. |
| KL3003 | `unpinned-image-tag` | on | warning | implemented | M2 | An image uses `:latest` or no tag at all (digests are fine). |
| KL3004 | `missing-readiness-probe` | off | info | implemented | M2 | A long-running workload container has no `readinessProbe`. |
| KL3005 | `single-replica` | off | info | implemented | M2 | A Deployment or StatefulSet sets `replicas: 1`. |
| KL3006 | `blocking-disruption-budget` | off | warning | implemented | M10 | A PodDisruptionBudget that allows no disruption (`maxUnavailable: 0` or `0%`, or `minAvailable: 100%`), so a node drain cannot evict the pods it covers. |
| KL3007 | `unmatched-service-selector` | on | warning | implemented | M10 | A Service selects none of the pods defined in its file, which has the workload it was probably written for. |
| KL3008 | `autoscaled-replicas` | on | warning | implemented | M10 | A workload sets `replicas` while a HorizontalPodAutoscaler in the same file scales it, so an apply resets the autoscaler's count or conflicts with it. |

KL3004 checks the regular containers of Deployments, StatefulSets, DaemonSets,
ReplicaSets and ReplicationControllers only.

**Why:** these run long and are what Services route to. Jobs and CronJobs run to
completion, so readiness gates nothing. Nothing rolls out a bare Pod, and bare Pods are
rare in production. Sidecars are usually injected or third-party, so their authors, not
the manifest's, choose their probes. Kubernetes rejects `readinessProbe` on plain init
and ephemeral containers.

**Rejected:** checking bare Pods (noise from test and debug pods); checking sidecars
(findings the manifest author often cannot fix); checking Jobs and CronJobs.

KL3005 reports only an explicit `replicas: 1`, not a missing `replicas`, although
Kubernetes defaults a missing one to 1.

**Why:** a HorizontalPodAutoscaler owns `replicas` when one targets the workload, and
its documentation asks manifests to leave the field out. The autoscaler often lives in
another file, chart or repository, so reporting a missing field would flag every
autoscaled workload.

**Rejected:** reporting a missing `replicas` (noise on every autoscaled workload);
checking ReplicaSets and ReplicationControllers (a ReplicaSet is usually owned by a
Deployment, and ReplicationControllers are legacy).

KL3006 ships off by default.

**Why:** a budget that allows no disruption is often there on purpose, and no field says
so. On 68 public repositories (45,200 objects) it reported 13 budgets: six
samples of a policy that forbids them, six in `kubernetes/k8s.io` that keep the cluster
autoscaler and drains away from running CI jobs (four of them say so in a comment), and
one in `grafana/mimir` that holds every ingester in place while a migration runs. None
was a mistake.

**Rejected:** shipping it on (every finding outside the samples was a false positive);
reporting an integer `minAvailable`, or a percentage below 100 that rounds up to every pod
(the number of pods is in another object, and an autoscaler can change it).

KL3007 reports a Service only when its file also has the workload it was probably written
for, tied to it by a name or a typo, and nothing suggests that the pods come from elsewhere.

**Why:** a file often holds a Service without its pods. Of 4,157 Services next to a
workload in 68 public repositories (45,200 objects), 58 match no pod template of their
file. In most of them the pods come from a custom resource (Argo Rollouts, the Prometheus
operator), from another file or from the cluster itself, or a controller or the program in
the pod adds the label (`statefulset.kubernetes.io/pod-name`, the `role` of Patroni). The
rest are examples with a missing Deployment and test data that is wrong by design. The rule
reports none of the 58, so two more runs measured it on the same repositories:

- With one character removed from a selector that matched, in 952 files, it reported 691.
- With each Service that matched next to one other workload of its directory, as if its own
  pods were in another file, it reported 15 of 9,330.

**Rejected:** reporting every Service next to a workload in its namespace, as the roadmap
first described it (the 58 above); reporting a label key that the template lacks, such as
`app.kubernetes.io/name` next to `app` (Kustomize can add it to the templates only);
skipping only the labels that known controllers add (Patroni and Longhorn label their own
pods, and no list can hold every such program); counting every similar value as a typo
(`api-v1` and `api-v2`, or `cart-db` and `card-db`, can be two workloads); looking for the
pods in the other files of the run (an unrelated file with the same label would hide a
finding, and an editor checks one file).

KL3008 covers the built-in kinds an autoscaler can scale, and only a count above 0.

**Why:** a v1.38.0 controller manager scaled a Deployment from the 2 replicas of its file to
4, a client side `kubectl apply` of the same file set it back to 2, and a server side one
failed with a conflict on `.spec.replicas`. With `replicas: 0` the autoscaler reported
`ScalingDisabled`, which makes 0 a way to pause a workload. In 68 public repositories
(45,200 objects), 49 autoscalers are in the same file as their target: 41 targets leave
`replicas` out, 5 are built-in kinds that set it, all reported, and 3 are custom resources
that set it.

**Rejected:** custom resources such as an Argo Rollouts `Rollout` (their definition says
which field holds the count, and it is not in the file); skipping an autoscaler whose
`minReplicas` and `maxReplicas` both equal `replicas` (they agree only until one of the
three changes); reporting `replicas: 0` when `minReplicas` is 0 too (each apply then stops
the workload and turns the autoscaler off, but the file looks the same as one that pauses
the workload); a fix that removes the field (the next apply can set a running workload to 1
replica, as the explanation describes).
