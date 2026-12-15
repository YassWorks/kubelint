## What it does

Reports `seccompProfile.type: Unconfined` in the pod's `securityContext` and in the
`securityContext` of every container, init container and ephemeral container, in a Pod
and in the pod template of every workload kind. The pod's setting is reported even when
each container sets its own profile, as Pod Security admission does.

## Why it matters

seccomp filters the system calls a process may make. `RuntimeDefault` applies the
container runtime's profile, which blocks calls that containers rarely need and that
kernel exploits often rely on, such as `unshare` to create new namespaces. `Unconfined`
turns the filter off, so the whole kernel interface is open to the container.

The `baseline` Pod Security Standard forbids `Unconfined`. A namespace that enforces it
rejects such a Pod (`seccompProfile`), and warns about such a workload.

A container that needs a call the default profile blocks (some debuggers and tracers)
should get a `Localhost` profile that allows that call and keeps the others filtered.

A Windows pod (`os.name: windows`) is not reported: Kubernetes rejects any
`seccompProfile` there, so remove the field instead.

The `seccomp.security.alpha.kubernetes.io` annotations have no effect since Kubernetes
1.27 and are not reported.

## Example

```yaml
spec:
  securityContext:
    seccompProfile:
      type: Unconfined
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
