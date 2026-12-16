## What it does

Reports a `host` in the `httpGet` or `tcpSocket` action of a container's
`livenessProbe`, `readinessProbe` and `startupProbe`, and of its `lifecycle.postStart`
and `lifecycle.preStop` handlers, in every container and sidecar init container
(`restartPolicy: Always`), in a Pod and in the pod template of every workload kind. An
empty `host` is not reported. Ephemeral containers and other init containers get no
finding: Kubernetes rejects any probe or lifecycle handler there, so remove it instead.

## Why it matters

The kubelet runs probes and `httpGet` handlers from the node. Without `host`, it
connects to the pod's IP. With `host`, it connects to whatever address the manifest
names: the node itself (`localhost`), another pod or a service outside the cluster.
Whoever writes the pod spec can then make the kubelet send requests from the node to
any address the node can reach. A `tcpSocket` lifecycle handler is never run, but Pod
Security admission still checks its `host`.

The `baseline` Pod Security Standard forbids a `host` there from Kubernetes 1.34. A
namespace that enforces it rejects such a Pod (`probe or lifecycle host`), and warns
about such a workload.

## Example

```yaml
containers:
- name: web
  image: example/web:1.4
  livenessProbe:
    httpGet:
      host: 10.0.0.5
      path: /healthz
      port: 8080
```

Use instead:

```yaml
containers:
- name: web
  image: example/web:1.4
  livenessProbe:
    httpGet:
      path: /healthz
      port: 8080
```

To send the request with another `Host` header, set it in `httpGet.httpHeaders`.
