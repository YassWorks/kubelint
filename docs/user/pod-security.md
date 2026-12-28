# Pod Security

Kubernetes defines three Pod Security Standards: `privileged`, which allows everything,
`baseline`, which blocks the known ways a pod takes over its node, and `restricted`,
which adds the hardening a pod should have. This page covers the last two. The PodSecurity admission controller enforces the level
named by a namespace label (`pod-security.kubernetes.io/enforce: restricted`): it
rejects a Pod that breaks a check of that level, and warns about a workload whose pod
template does.

kubelint has a rule for each check, so its findings predict those rejections before
anything reaches the cluster. The rules for `baseline` are on by default. The rules
for what `restricted` adds are off by default, because most workloads do not meet
`restricted`; turn them on for a cluster that enforces it.

## The `baseline` checks

Each row is a check of the `pod-security-admission` policy, the reason the API server
prints when the check fails, and the rule that reports it.

| Check | Reason the server prints | Rule | Default |
| --- | --- | --- | --- |
| `windowsHostProcess` | `hostProcess` | [KL2015 `windows-host-process`](../rules/KL2015.md) | on |
| `hostNamespaces` | `host namespaces` | [KL2004 `host-namespace`](../rules/KL2004.md) | on |
| `privileged` | `privileged` | [KL2001 `privileged-container`](../rules/KL2001.md) | on |
| `capabilities_baseline` | `non-default capabilities` | [KL2006 `dangerous-capability`](../rules/KL2006.md) | on |
| `hostPathVolumes` | `hostPath volumes` | [KL2005 `host-path-volume`](../rules/KL2005.md), and [KL2007 `docker-socket-mount`](../rules/KL2007.md) for a runtime socket | on |
| `hostPorts` | `hostPort` | [KL2010 `host-port`](../rules/KL2010.md) | on |
| `appArmorProfile` | `forbidden AppArmor profile` (or `profiles`) | [KL2012 `unconfined-apparmor-profile`](../rules/KL2012.md) | on |
| `seLinuxOptions` | `seLinuxOptions` | [KL2014 `custom-selinux-options`](../rules/KL2014.md) | on |
| `procMount` | `procMount`, though validation rejects `Unmasked` without `hostUsers: false` first | [KL2017 `unmasked-proc-mount`](../rules/KL2017.md) | on |
| `seccompProfile_baseline` | `seccompProfile` | [KL2011 `unconfined-seccomp-profile`](../rules/KL2011.md) | on |
| `sysctls` | `forbidden sysctls` | [KL2013 `unsafe-sysctl`](../rules/KL2013.md) | on |
| `hostProbesAndHostLifecycle` | `probe or lifecycle host` | [KL2016 `probe-or-lifecycle-host`](../rules/KL2016.md) | on |

## The `restricted` checks

`restricted` makes every `baseline` check and the checks below. Four of them replace a
`baseline` check at the `restricted` level and forbid more. For those, the `baseline`
rule keeps the part `baseline` forbids, and the `restricted` rule reports the rest, so
no value gets two findings.

| Check | Reason the server prints | Rule | Default |
| --- | --- | --- | --- |
| `restrictedVolumes` (replaces `hostPathVolumes`) | `restricted volume types` | [KL2020 `restricted-volume-type`](../rules/KL2020.md), with KL2005 for `hostPath` | off |
| `allowPrivilegeEscalation` | `allowPrivilegeEscalation != false` | [KL2002 `privilege-escalation-allowed`](../rules/KL2002.md) | off |
| `runAsNonRoot` | `runAsNonRoot != true` | [KL2003 `run-as-root`](../rules/KL2003.md) | off |
| `runAsUser` | `runAsUser=0` | [KL2003 `run-as-root`](../rules/KL2003.md) | off |
| `seccompProfile_restricted` (replaces `seccompProfile_baseline`) | `seccompProfile` | [KL2018 `missing-seccomp-profile`](../rules/KL2018.md), with KL2011 for `Unconfined` | off |
| `capabilities_restricted` (replaces `capabilities_baseline`) | `unrestricted capabilities` | [KL2019 `unrestricted-capabilities`](../rules/KL2019.md), with KL2006 for what `baseline` forbids | off |
| `procMount_restricted` (replaces `procMount`) | `procMount` | [KL2021 `user-namespace-proc-mount`](../rules/KL2021.md), with KL2017 outside a user namespace | off |
| `cgroupOptions` | `cgroupOptions` | [KL2022 `writable-cgroup-mount`](../rules/KL2022.md), from 1.38 | off |

## Turning on the `restricted` rules

A selector names the rules that run. A category selects only its rules that are on by
default, so list the four categories to keep the default rules, then the `restricted`
rules by code:

```toml
[lint]
select = [
  "syntax", "correctness", "security", "reliability",
  "KL2002", "KL2003", "KL2018", "KL2019", "KL2020", "KL2021", "KL2022",
]
```

The same selection on the command line:

```bash
kubelint check --select syntax,correctness,security,reliability,KL2002,KL2003,KL2018,KL2019,KL2020,KL2021,KL2022 .
```

[Configuration](configuration.md#selecting-rules) explains selectors.

## Where kubelint and the cluster can differ

- **The Kubernetes version.** Some checks depend on the version: the sysctls that
  `baseline` allows grew over time, and `hostCgroupNamespace` and `cgroupOptions` are
  new in 1.38. The rules follow `--kubernetes-version`, so lint with the version the
  cluster runs ([schema validation](schema-validation.md#choosing-the-kubernetes-version)).
- **Feature gates.** Two fields are new in 1.38 behind gates that are off by default:
  a container's `hostCgroupNamespace` (`CgroupNamespacesSupport`, reported by
  [KL2004](../rules/KL2004.md)) and `cgroupOptions` (`CgroupOptions`, reported by
  [KL2022](../rules/KL2022.md)). Without its gate the server drops the field and Pod
  Security never sees it, so these findings predict a rejection only on a cluster that
  turned the gate on.
- **The policy version.** A namespace can pin an older policy
  (`pod-security.kubernetes.io/enforce-version: v1.34`), and the cluster then applies
  that version's checks: a 1.38 server rejects the sysctl `net.ipv4.tcp_notsent_lowat`
  there, which the `latest` policy allows since 1.37. kubelint applies the policy of the
  selected Kubernetes version, so lint with the pinned version when it is one that
  kubelint supports.
- **Exemptions.** The admission configuration can exempt users, runtime classes and
  namespaces from every check. kubelint cannot see them: suppress the findings for an
  exempt workload ([suppressions](suppressions.md)).
- **Pods the server rejects first.** A value that validation rejects (a misspelled
  `procMount`, or `Unmasked` without `hostUsers: false`) never reaches Pod Security, so the server's
  answer is a validation error. Some security rules still report such a value (KL2017
  reports `procMount: unmasked`), and the correctness and schema rules report the rest.
