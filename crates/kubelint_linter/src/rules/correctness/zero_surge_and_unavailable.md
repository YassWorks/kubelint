## What it does

Reports a Deployment or DaemonSet rolling update whose `maxSurge` and `maxUnavailable`
are both 0, written as a number or as a percentage such as `0%`. A quoted `"0"` counts
too: the server rejects it as a percentage and also reads it as 0.

## Why it matters

A rolling update replaces pods by starting extra ones (`maxSurge`) or by stopping old
ones first (`maxUnavailable`). With both at 0 it can do neither, so the API server
rejects the object: ``may not be 0 when `maxSurge` is 0`` for a Deployment and `cannot
be 0 when maxSurge is 0` for a DaemonSet.

A field that is left out takes its default. For a Deployment both default to `25%`, so
`maxUnavailable: 0` on its own is fine. For a DaemonSet `maxSurge` defaults to 0, so
`maxUnavailable: 0` on its own is rejected. A strategy of another `type`, such as
`Recreate` or `OnDelete`, is not a rolling update and is not reported. An empty `type`
defaults to `RollingUpdate`.

## Example

```yaml
apiVersion: apps/v1
kind: DaemonSet
metadata:
  name: agent
spec:
  selector:
    matchLabels:
      app: agent
  updateStrategy:
    rollingUpdate:
      maxUnavailable: 0
  template:
    metadata:
      labels:
        app: agent
    spec:
      containers:
        - name: agent
          image: registry.example.com/agent:1.0
```

Use instead:

```yaml
apiVersion: apps/v1
kind: DaemonSet
metadata:
  name: agent
spec:
  selector:
    matchLabels:
      app: agent
  updateStrategy:
    rollingUpdate:
      maxSurge: 1
      maxUnavailable: 0
  template:
    metadata:
      labels:
        app: agent
    spec:
      containers:
        - name: agent
          image: registry.example.com/agent:1.0
```
