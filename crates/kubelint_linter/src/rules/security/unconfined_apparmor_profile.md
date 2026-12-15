## What it does

Reports `appArmorProfile.type: Unconfined` in the pod's `securityContext` and in the
`securityContext` of every container, init container and ephemeral container, in a Pod
and in the pod template of every workload kind. The pod's setting is reported even when
each container sets its own profile, as Pod Security admission does.

It also reports the older annotation
`container.apparmor.security.beta.kubernetes.io/<container>: unconfined` on the pod
(in a workload, on its pod template), when it names a container of the pod.

## Why it matters

AppArmor is a Linux security module that limits which files, mounts and other
resources a process may use, as a second wall behind the container's other settings.
`RuntimeDefault` applies the container runtime's default profile on nodes that run
AppArmor. `Unconfined` turns the module off for the container, so a process that breaks
out of its other limits meets nothing more.

The `baseline` Pod Security Standard forbids `Unconfined`. A namespace that enforces it
rejects such a Pod (`forbidden AppArmor profile`), and warns about such a workload.

A Windows pod (`os.name: windows`) gets no finding for the field: Kubernetes rejects any
`appArmorProfile` there, so remove the field instead. The annotation is checked in every
pod. It has been deprecated since Kubernetes 1.30 in favor of the field.

## Example

```yaml
spec:
  containers:
  - name: web
    image: example/web:1.4
    securityContext:
      appArmorProfile:
        type: Unconfined
```

Use instead:

```yaml
spec:
  containers:
  - name: web
    image: example/web:1.4
    securityContext:
      appArmorProfile:
        type: RuntimeDefault
```
