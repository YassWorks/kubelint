## What it does

Reports a field that the Kubernetes API schema of the object's kind does not define,
such as `replica` instead of `replicas`, or `image` written one level too high. It
checks against the Kubernetes version selected with `--kubernetes-version` (the newest
supported one by default), so a field added in a later release is reported for an
older one.

Custom resources and API versions that the selected Kubernetes version does not have
are not checked. The keys of maps, such as labels, annotations or `ConfigMap` data, are
names you choose and are never reported.

## Why it matters

`kubectl apply` checks fields strictly, so the API server rejects the whole object with
`strict decoding error: unknown field`. With `--validate=false`, the server drops the
field without a word instead, and the setting you wrote never takes effect: a
misspelled `resources` leaves the container without limits.

## Example

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replica: 3
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          imagePullpolicy: Always
```

Use instead:

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: 3
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          imagePullPolicy: Always
```
