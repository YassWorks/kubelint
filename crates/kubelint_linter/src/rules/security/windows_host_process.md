## What it does

Reports `windowsOptions.hostProcess: true` in the pod's `securityContext` and in the
`securityContext` of every container, init container and ephemeral container, in a Pod
and in the pod template of every workload kind.

A pod with `os.name: linux` gets no finding: Kubernetes rejects any `windowsOptions`
there, so remove the field instead.

## Why it matters

A HostProcess container runs as a process directly on the Windows node, not in an
isolated container. It shares the node's network, can reach the node's file system and
runs as the host user that `runAsUserName` names, such as `NT AUTHORITY\SYSTEM`. That
is privileged access to the node, which is why kubelint reports it as an error, like a
privileged container (KL2001).

The `baseline` Pod Security Standard forbids it. A namespace that enforces it rejects
such a Pod (`hostProcess`), and warns about such a workload.

A HostProcess pod must also set `hostNetwork: true`, which KL2004 reports.

## Example

```yaml
spec:
  os:
    name: windows
  hostNetwork: true
  securityContext:
    windowsOptions:
      hostProcess: true
      runAsUserName: NT AUTHORITY\SYSTEM
  containers:
  - name: agent
    image: example/agent:1.4
```

Use instead:

```yaml
spec:
  os:
    name: windows
  containers:
  - name: agent
    image: example/agent:1.4
```

A node agent that must run on the host belongs in a namespace that does not enforce
`baseline`, with this rule turned off for it.
