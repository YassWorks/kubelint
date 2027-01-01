## What it does

Reports a Deployment or DaemonSet rolling update whose `maxSurge` and `maxUnavailable`
are both 0, written as a number or as a percentage such as `0%`. A quoted `"0"` counts
too: the server rejects it as a percentage and also reads it as 0.

From Kubernetes 1.37, it also reports a StatefulSet rolling update whose
`maxUnavailable` is 0. Use `--kubernetes-version` to choose the version.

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

A StatefulSet has no `maxSurge`. From 1.37, where the `MaxUnavailableStatefulSet`
feature gate is on by default, the server reads its `maxUnavailable`: a value of 0 is
rejected with `cannot be 0`, and a value left out defaults to 1. On 1.35 and 1.36 the
gate is off by default and the server drops the field without a word, so the rule does
not report it for those versions.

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
