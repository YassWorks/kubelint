## What it does

Reports every container, init container and ephemeral container that sets no
`seccompProfile` in its `securityContext`, in a Pod or in the pod template of a workload
whose pod `securityContext` sets none either. A null `seccompProfile` counts as none.

This is the `restricted` Pod Security check `seccompProfile_restricted`, which the
`baseline` standard does not make. The rule is off by default: select it by name or code
(`--select KL2018`) on a cluster that enforces `restricted`.

## Why it matters

seccomp filters the system calls a process may make. A container without a profile runs
`Unconfined` unless the node's kubelet turns on its `seccompDefault` option, which is off
by default. The whole kernel interface is then open to the container, including calls
that kernel exploits rely on.

The `restricted` Pod Security Standard requires `RuntimeDefault` or `Localhost` on the
pod or on every container. A namespace that enforces it rejects such a Pod
(`seccompProfile`), and warns about such a workload.

A profile set to `Unconfined` is reported by KL2011 `unconfined-seccomp-profile`
instead. Only a Linux pod is reported, one without `os` or with `os.name: linux`: a
Windows pod (`os.name: windows`) may not set `seccompProfile`, and `restricted` exempts
it from this check.

## Example

```yaml
spec:
  containers:
  - name: web
    image: example/web:1.4
```

Use instead:

```yaml
spec:
  securityContext:
    seccompProfile:
      type: RuntimeDefault
  containers:
  - name: web
    image: example/web:1.4
```
