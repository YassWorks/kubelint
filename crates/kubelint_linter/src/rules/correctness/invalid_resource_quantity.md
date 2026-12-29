## What it does

Reports a CPU, memory or storage amount that the API server rejects, in container and
pod resources, pod overhead, `emptyDir.sizeLimit`, persistent volume claims, resource
quotas and limit ranges: one that is not a valid Kubernetes quantity, and a negative
one where the server checks the sign.

## Why it matters

Kubernetes writes amounts as a number with an optional, case-sensitive suffix: `Ki`,
`Mi`, `Gi`, `Ti`, `Pi`, `Ei` (powers of 1024), `n`, `u`, `m`, `k`, `M`, `G`, `T`, `P`,
`E` (powers of 1000) or an exponent such as `e3`. Units from other tools, like `512mb`,
`1GB`, `1K` or `0.5cores`, are rejected by the API server and the whole object fails to
apply. Note that `m` means milli: `memory: 512m` is half a byte, not 512 megabytes.

CPU is counted in cores without a unit: `0.5` and `500m` both mean half a core.

An amount of a resource cannot be below zero. The server rejects a negative request or
limit of a container or a pod, a negative pod overhead, `emptyDir.sizeLimit`, resource
quota and requested claim `storage`. It accepts a negative value on its own in the
`max`, `min`, `default` and `defaultRequest` of a limit range, in the `limits` of a
claim and in its requests other than `storage`, so this rule leaves those alone.

## Example

```yaml
resources:
  requests:
    cpu: 0.5cores
    memory: 512mb
```

Use instead:

```yaml
resources:
  requests:
    cpu: 500m
    memory: 512Mi
```
