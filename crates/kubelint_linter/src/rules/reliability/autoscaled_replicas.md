## What it does

Reports a Deployment, StatefulSet, ReplicaSet or ReplicationController that sets
`replicas` while a HorizontalPodAutoscaler in the same file has it as its
`scaleTargetRef`. A `replicas: 0` is skipped, because it turns the autoscaler off until
someone scales the workload up. Both objects must write the same `metadata.namespace`, or
none: where an object without one lands depends on `kubectl apply -n`.

## Why it matters

The autoscaler writes the count it chose to the same field, so the file and the autoscaler
overwrite each other. Each `kubectl apply` that finds another count resets it to the one in
the file. Under load that stops pods that are needed, until the autoscaler starts them
again. A server side apply fails instead, once the autoscaler has changed the count
(`conflict with "kube-controller-manager" with subresource "scale" using apps/v1:
.spec.replicas`), and with `--force-conflicts` it resets the count too.

Without `replicas` in the file, an apply leaves the count alone.

## Removing it from a running workload

For a workload that already runs, the first `kubectl apply` without `replicas` sets the
count to the default of 1, and the autoscaler has to scale it up again. To avoid that,
remove `replicas` from the file, then record the new file as the last applied one, which
does not change the workload:

```bash
kubectl apply set-last-applied -f web.yaml
```

Later applies then keep the count. With server side apply no step is needed while the
autoscaler was the last to change the count, because it then owns the field. When an apply
was the last, the first apply without `replicas` sets the count to 1 there too.

## Example

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: 3
  selector:
    matchLabels:
      app: web
  template:
    metadata:
      labels:
        app: web
    spec:
      containers:
        - name: web
          image: nginx:1.27
---
apiVersion: autoscaling/v2
kind: HorizontalPodAutoscaler
metadata:
  name: web
spec:
  scaleTargetRef:
    apiVersion: apps/v1
    kind: Deployment
    name: web
  minReplicas: 3
  maxReplicas: 10
```

Use instead, for the Deployment:

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  selector:
    matchLabels:
      app: web
  template:
    metadata:
      labels:
        app: web
    spec:
      containers:
        - name: web
          image: nginx:1.27
```
