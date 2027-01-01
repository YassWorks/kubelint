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

And it reports a pod-level request below what the containers request together, and a
pod-level huge pages limit below what their limits add up to. The regular containers
and sidecars (init containers with `restartPolicy: Always`) add up, and each other init
container counts on its own, together with the sidecars started before it, when it
needs more. In a Pod, the server fills in two values before it compares: a container
without a request gets its limit as the request, and a pod-level limit of CPU or memory
without a request gets the containers' requests added up as the request, so the rule
does the same. It fills in neither in a pod template, such as a Deployment's, so the
rule reads only the written values there.

In a LimitRange item, it reports the values that are out of order: a `min` above the
`max`, a `defaultRequest` below the `min` or above the `default` or the `max`, a `default`
below the `min` or above the `max`, and a `maxLimitRequestRatio` above the `max` divided
by the `min`. For a resource a node cannot overcommit, it also reports a `defaultRequest`
that differs from the `default`. In a `Container` item the server first fills in a
missing `default` from the `max`, and a missing `defaultRequest` from the `default`, or
else from the `min`, so the rule does too, and reports a pair of written values once
even when the server compares them through a value it filled in. A `Pod` item may not
have a `default` or `defaultRequest` at all, which the server rejects without comparing
them, so the rule does not compare them either. Values too large to count in nanos
(above about `1.7e29`) are not compared, nor is a ratio when a value reaches
`9223372036854775` whole units, where the server divides values that saturate and its
answer differs between versions.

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
For the same reason the pod must request at least what its containers request together
(`must be greater than or equal to aggregate container requests of 2`), and for huge
pages, which a node cannot overcommit, the pod-level limit must cover the containers'
limits (`must be greater than or equal to aggregate container limits of 4Mi`).

A LimitRange sets the smallest and largest values a container, pod or claim in its
namespace may ask for, and the values a container gets when it sets none. Values out of
order could never all hold, so the server rejects the LimitRange (`min value 2 is greater
than max value 1`, `default request value 4 is greater than default limit value 3`,
`ratio 8 is greater than max/min = 4.000000`). It rounds each value up to a thousandth
before it compares, so `1500u` and `1200u` are equal (both `2m`), and so does the rule.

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
