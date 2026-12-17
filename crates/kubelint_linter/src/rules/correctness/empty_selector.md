## What it does

Reports a Deployment, ReplicaSet, DaemonSet or StatefulSet whose `spec.selector` has no
labels in `matchLabels` and no items in `matchExpressions`: `selector: {}`,
`matchLabels: {}` or `matchExpressions: []`.

## Why it matters

An empty label selector matches every pod in the namespace, so a workload with one would
claim pods that belong to other workloads. The API server rejects it with "empty
selector is invalid".

The API server accepts an empty selector on a Job and on a ReplicationController, so the
rule does not report them. A missing selector is reported by KL1103.

A selector whose labels are all null (`app: ~`) is not reported either: `kubectl apply`
drops a null label and the server rejects the empty selector, while `kubectl create`
stores it as an empty value, which the server accepts.

## Example

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  selector: {}
  template:
    metadata:
      labels:
        app: web
    spec:
      containers:
        - name: web
          image: nginx:1.27
```

Use instead:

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
