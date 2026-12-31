## What it does

Reports a CPU, memory or storage amount that the API server rejects, in container and
pod resources, pod overhead, `emptyDir.sizeLimit`, persistent volume claims, resource
quotas and limit ranges: one that is not a valid Kubernetes quantity, a negative one
where the server checks the sign, a claim that requests zero `storage`, and a limit range
`maxLimitRequestRatio` below 1.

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

A persistent volume claim, or a StatefulSet's claim template, must request more than
zero `storage` (`must be greater than zero`), in any spelling: `0`, `0Gi` and `-0` are
all zero. A claim's `storage` limit and the other amounts above may be zero.

A limit range's `maxLimitRequestRatio` caps how many times its request a limit may be,
and the server wants it to be 1 or more (`ratio 500m is less than 1`), so a zero or
negative ratio is rejected too. The server rounds a ratio up to a thousandth before it
checks it, so `0.9995` counts as 1 and is accepted, while `999m` is rejected.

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
