## What it does

Reports a container port that sets `hostPort`, in `containers` and `initContainers`, in
a Pod and in the pod template of every workload kind. `hostPort: 0` and a null
`hostPort` mean no host port and are not reported, and neither is any port of a pod
with `hostNetwork: true`, which KL2004 reports.

## Why it matters

A `hostPort` binds the port on the node's own network address and forwards it to the
container. The pod then answers on that node from outside the cluster network, without
a Service in front of it. Only one pod per node can hold a given host IP, port and
protocol, so a second replica cannot be scheduled on the same node, and the scheduler
must keep the port free on every node it picks.

The `baseline` Pod Security Standard forbids host ports. A namespace that enforces it
rejects such a Pod (`hostPort`), and warns about such a workload.

A pod with `hostNetwork: true` opens every container port on the node, and Pod Security
admission names `hostPort` for it too. KL2004 reports `hostNetwork`, and KL2010 does not
report its ports again.

## Example

```yaml
containers:
- name: web
  image: example/web:1.4
  ports:
  - containerPort: 8080
    hostPort: 80
```

Use instead:

```yaml
containers:
- name: web
  image: example/web:1.4
  ports:
  - containerPort: 8080
```

and expose the port with a Service, of `type: NodePort` or `LoadBalancer` when clients
outside the cluster must reach it.
