## What it does

Reports every container and init container whose
`securityContext.cgroupOptions.mountMode` is set to a value other than `ReadOnly` (that
is, `ReadWrite`), in a Pod or in the pod template of a workload. The field is new in
Kubernetes 1.38, so the rule reports nothing for an older `--kubernetes-version`, where
KL1101 `unknown-field` reports the field itself.

This is the `restricted` Pod Security check `cgroupOptions`, which the `baseline`
standard does not make. The rule is off by default: select it by name or code
(`--select KL2022`) on a cluster that enforces `restricted`.

## Why it matters

A container sees the cgroup filesystem under `/sys/fs/cgroup`, where the kernel keeps
the limits of its processes. Without `mountMode`, the container runtime picks the mode.
`mountMode: ReadWrite` asks for a cgroup filesystem the container can write to, so its
processes can create cgroups and change the control files they reach, and the kubelet
starts such a container only on a node with cgroup v2. Only tools that manage processes
themselves, such as an init system or a container runtime inside the container, need
that.

The `restricted` Pod Security Standard allows only `ReadOnly` or no `mountMode` at all.
A namespace that enforces it rejects such a Pod (`cgroupOptions`), and warns about such
a workload. The field needs the alpha `CgroupOptions` feature gate, which is off by
default in 1.38: without it the API server drops `cgroupOptions` without a word.

## Example

```yaml
spec:
  containers:
  - name: runner
    image: runner:1.0
    securityContext:
      cgroupOptions:
        mountMode: ReadWrite
```

Use instead:

```yaml
spec:
  containers:
  - name: runner
    image: runner:1.0
    securityContext:
      cgroupOptions:
        mountMode: ReadOnly
```
