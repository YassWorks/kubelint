## What it does

Reports a `securityContext.procMount` other than `Default` in every container, init
container and ephemeral container, in a Pod and in the pod template of every workload
kind.

The answer follows `--kubernetes-version`. From Kubernetes 1.35, `baseline` allows
`Unmasked` in a pod with `hostUsers: false`, which runs it in its own user namespace,
and such a pod gets no finding. On 1.34 every `Unmasked` is reported.

A Windows pod (`os.name: windows`) gets no finding: Kubernetes rejects any
`procMount` there, so remove the field instead.

## Why it matters

The container runtime mounts a `/proc` for each container with some paths made
read-only, such as `/proc/sys`, and others hidden, such as `/proc/keys` and
`/proc/timer_list`. These paths show kernel information or settings of the whole node,
not of the container. `procMount: Unmasked` asks the runtime to skip both, so the
container sees all of `/proc` as the kernel gives it.

The `baseline` Pod Security Standard forbids it, except in a pod with its own user
namespace from Kubernetes 1.35. A namespace that enforces it rejects such a Pod
(`procMount`), and warns about such a workload. Kubernetes itself accepts `Unmasked`
only in a pod with `hostUsers: false`.

## Example

```yaml
spec:
  containers:
  - name: builder
    image: example/builder:1.4
    securityContext:
      procMount: Unmasked
```

Use instead:

```yaml
spec:
  containers:
  - name: builder
    image: example/builder:1.4
```

A container that builds or runs other containers and needs the whole `/proc` can run in
a pod with `hostUsers: false`, which `baseline` allows from Kubernetes 1.35.
