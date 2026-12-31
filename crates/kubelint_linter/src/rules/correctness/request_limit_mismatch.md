## What it does

Reports a container or pod-level `resources` block whose request for a resource is above
its limit for the same resource. For a resource that a node cannot overcommit, an
extended resource such as `nvidia.com/gpu` or huge pages (`hugepages-2Mi`), it also
reports a request below the limit, and a request without a limit. A request whose value
is null is not reported: kubectl drops it. Nor is a pod-level huge pages request without
a limit when a container sets a limit for the same huge pages: from Kubernetes 1.37 a
Pod gets that limit from its containers.

It also reports a container limit above the pod-level limit for the same resource. The
server compares the limits of the regular containers, and from Kubernetes 1.38 those of
init containers and sidecars too, so the rule follows `--kubernetes-version`.

## Why it matters

A request is what the scheduler reserves on a node, and a limit is the most the
container may use, so a request above the limit cannot be met. The API server rejects
the object (`must be less than or equal to cpu limit of 1`).

A node cannot overcommit extended resources and huge pages, so the server requires
their request and limit to be equal (`must be equal to nvidia.com/gpu limit of 1`), and
rejects a request without a limit (`Limit must be set for non overcommitable
resources`). A request that is left out takes the value of the limit, so writing only
the limit is enough.

The pod-level `resources` set a budget that all the containers of the pod share, so no
single container may be allowed more than the whole pod: the server rejects a container
limit above the pod's (`must be less than or equal to pod limits of 1`).

Quantities are compared by value, as the server compares them: `1` equals `1000m`, and
`1Gi` (1024 × 1024 × 1024 bytes) is above `1G` (1000 × 1000 × 1000 bytes). A YAML
number counts as the value YAML reads: `010` is 8. A value that is not a valid quantity,
or a negative one, is reported by KL1007 instead. The server does not compare the
pod-level `resources` of a Windows pod, which it rejects for having them at all, so
this rule does not either.

## Example

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: app
spec:
  containers:
    - name: app
      image: registry.example.com/app:1.0
      resources:
        requests:
          cpu: "2"
          memory: 1Gi
        limits:
          cpu: "1"
          memory: 1G
```

Use instead:

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: app
spec:
  containers:
    - name: app
      image: registry.example.com/app:1.0
      resources:
        requests:
          cpu: "1"
          memory: 1Gi
        limits:
          cpu: "2"
          memory: 1Gi
```
