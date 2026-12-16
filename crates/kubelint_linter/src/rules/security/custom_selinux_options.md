## What it does

Reports `seLinuxOptions` that the `baseline` Pod Security Standard forbids, in the pod's
`securityContext` and in the `securityContext` of every container, init container and
ephemeral container, in a Pod and in the pod template of every workload kind:

- a `user` or a `role`, unless empty;
- a `type` other than empty, `container_t`, `container_init_t`, `container_kvm_t` or
  `container_engine_t`.

`level` is not reported: `baseline` allows any level, such as `s0:c123,c456`.

A Windows pod (`os.name: windows`) gets no finding: Kubernetes rejects any
`seLinuxOptions` there, so remove the field instead.

## Why it matters

On a node that runs SELinux, the container runtime gives each container a label that
confines it to its own files and processes. The `container_*` types keep that
confinement. Another type can lift it: `spc_t`, for example, is an unconfined domain in
the container-selinux policy, so the container reaches the files of the node and of the
other containers. A custom user or role changes which types the process may enter.

The `baseline` Pod Security Standard forbids these settings. A namespace that enforces
it rejects such a Pod (`seLinuxOptions`), and warns about such a workload.

## Example

```yaml
spec:
  containers:
  - name: agent
    image: example/agent:1.4
    securityContext:
      seLinuxOptions:
        type: spc_t
```

Use instead:

```yaml
spec:
  containers:
  - name: agent
    image: example/agent:1.4
    securityContext:
      seLinuxOptions:
        level: "s0:c123,c456"
```

or remove `seLinuxOptions`, and the runtime picks the label.
