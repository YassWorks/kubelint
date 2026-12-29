## What it does

Reports a PodDisruptionBudget that allows no disruption: `maxUnavailable: 0`,
`maxUnavailable: 0%` or `minAvailable: 100%`. A budget without a `selector` is skipped,
because it covers no pod. Any other `minAvailable` is skipped too. It can also block every
eviction, such as `3` or `99%` (which rounds up) for three replicas, but the number of
replicas is not in the budget.

This rule is off by default, because some teams block evictions on purpose, for example
to protect long batch jobs from the cluster autoscaler. Enable it with
`--select KL3006` or in `kubelint.toml`.

## Why it matters

A node drain, for an upgrade or a repair, asks the eviction API to remove each pod. The
API refuses to evict a ready pod when the budget that covers it allows no more
disruptions (`Cannot evict pod as it would violate the pod's disruption budget`), and
`kubectl drain` then tries again every 5 seconds, by default without an end. With one of
these values the budget allows no disruption even when every replica is ready, so the
drain waits until a rollout replaces the pods, someone deletes them or the budget changes.
Deleting a pod directly and rolling out a new version do not go through the budget, so it
does not protect the workload from those.

For the pods of a workload such as a Deployment or StatefulSet, `maxUnavailable: 1` lets a
drain evict one pod at a time and wait for its replacement to be ready before the next.
With a single replica it lets the drain go on, at the cost of an outage until the new pod
is ready. A `maxUnavailable` percentage above zero rounds up, so `1%` allows at least one
pod too. The budget cannot count the replicas of a Job, a DaemonSet or a pod without an
owner, so for their pods only an integer `minAvailable` allows an eviction.

## Example

```yaml
apiVersion: policy/v1
kind: PodDisruptionBudget
metadata:
  name: web
spec:
  maxUnavailable: 0
  selector:
    matchLabels:
      app: web
```

Use instead:

```yaml
apiVersion: policy/v1
kind: PodDisruptionBudget
metadata:
  name: web
spec:
  maxUnavailable: 1
  selector:
    matchLabels:
      app: web
```
