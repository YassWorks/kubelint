## What it does

Reports every container, init container and ephemeral container that sets
`securityContext.procMount` to a value other than `Default` in a pod with
`hostUsers: false`, in a Pod or in the pod template of a workload. `Unmasked` is the only
other value Kubernetes accepts.

This is the `restricted` Pod Security check `procMount_restricted`. `baseline` allows
`Unmasked` in a pod with its own user namespace, so KL2017 `unmasked-proc-mount` skips
such a pod. `restricted` forbids it there too. The rule is off by default: select it by
name or code (`--select KL2021`) on a cluster that enforces `restricted`.

A Windows pod (`os.name: windows`) gets no finding: Kubernetes rejects any `procMount`
there, so remove the field instead. Nor does a pod whose `hostUsers` is not a boolean,
such as a template placeholder.

## Why it matters

By default a container runtime hides parts of `/proc` that describe the node's kernel,
such as `/proc/keys` and `/proc/timer_list`, and makes others read only, such as
`/proc/sys`. `procMount: Unmasked` asks the runtime to drop those masks. A pod with
`hostUsers: false` runs in a user namespace of its own, so root in the container is not
root on the node, which is why `baseline` allows it there. `restricted` still forbids
it: an unmasked `/proc` gives a process more of the kernel to read and attack, and
`Unmasked` is meant for tools that build or run containers inside a container.

A namespace that enforces `restricted` rejects such a Pod (`procMount`), and warns about
such a workload.

## Example

```yaml
spec:
  hostUsers: false
  containers:
  - name: builder
    image: builder:1.0
    securityContext:
      procMount: Unmasked
```

Use instead:

```yaml
spec:
  hostUsers: false
  containers:
  - name: builder
    image: builder:1.0
```
