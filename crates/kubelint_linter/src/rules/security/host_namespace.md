## What it does

Reports a pod spec that sets `hostNetwork`, `hostPID` or `hostIPC` to `true`, in a Pod
and in the pod template of every workload kind. From Kubernetes 1.38 it also reports a
container, init container or ephemeral container that sets `hostCgroupNamespace` to
`true`.

`hostCgroupNamespace` is new in 1.38 and needs the `CgroupNamespacesSupport` feature
gate, which is off by default: without it the API server drops the field, and the
container gets the container runtime's default cgroup namespace. It is reported anyway, because the
manifest asks for the node's namespace and a cluster with the gate on grants it.

## Why it matters

Each field removes one wall between the pod and its node:

| Field | What the pod gets |
| --- | --- |
| `hostNetwork` | The node's network interfaces. It can bind any port of the node, reach services listening only on `localhost` and sniff the node's traffic. |
| `hostPID` | Every process on the node. It can read their environment and command lines (where secrets often live) and, with enough privileges, signal or trace them. |
| `hostIPC` | The node's shared memory and message queues, which other processes use to pass data. |
| `hostCgroupNamespace` | The node's cgroup namespace. The container sees its place in the node's cgroup tree: `/proc/self/cgroup` lists the node's path for it instead of `/`. |

The `baseline` Pod Security Standard forbids all four. Some node agents need one of
them (a CNI plugin or a node exporter often needs `hostNetwork`). For those, silence
the finding for that object and say why.

## Example

```yaml
spec:
  hostNetwork: true
  hostPID: true
  containers:
  - name: web
    image: nginx:1.27
```

Use instead:

```yaml
spec:
  containers:
  - name: web
    image: nginx:1.27
    ports:
    - containerPort: 80
```

and expose the port with a Service. To let the containers of one pod see each other's
processes, use `shareProcessNamespace: true` instead of `hostPID`.
