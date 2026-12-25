## What it does

Reports a kind that the selected Kubernetes version still accepts but has deprecated,
and names what to use instead: the `v1` `Endpoints` kind, deprecated in Kubernetes 1.33
in favor of `discovery.k8s.io/v1` `EndpointSlice`.

It also reports an alpha or beta `apiVersion` that the selected version deprecated, such
as `resource.k8s.io/v1beta2` since 1.36. A cluster serves those only when it enables
them with `--runtime-config`. The help names the most stable version of the same group
that the selected version has, and says when its fields differ. A version that the
selected version deprecates too is never named. When no such version is left, as for
`coordination.k8s.io/v1alpha2` and `v1beta1` `LeaseCandidate` in 1.37 and 1.38, the help
says so.

When the fields differ, change the `apiVersion` first: `unknown-field` (KL1101) then
points at each field the new version does not have. On 1.35 to 1.37, a
`resource.k8s.io/v1beta1` ResourceClaim request names its class in `deviceClassName`, for example, which
`resource.k8s.io/v1` moves under `exactly`:

```yaml
spec:
  devices:
    requests:
      - name: gpu
        exactly:
          deviceClassName: gpu
```

## Why it matters

The API server accepts the object with a warning such as
`Warning: v1 Endpoints is deprecated in v1.33+; use discovery.k8s.io/v1 EndpointSlice`.
A deprecated alpha or beta version gets a warning such as
`resource.k8s.io/v1beta2 DeviceClass is deprecated in v1.36+, unavailable in v1.39+`,
and a later release stops serving it, which `removed-api-version` (KL1104) reports.
Endpoints stays served, as Kubernetes keeps a stable API for compatibility, but new
features go to EndpointSlice only, and every write of the object prints that warning.
An EndpointSlice is written differently: `addressType`, `endpoints` and a
`kubernetes.io/service-name` label take the place of `subsets`.

## Example

```yaml
apiVersion: v1
kind: Endpoints
metadata:
  name: external-db
subsets:
  - addresses:
      - ip: 10.0.0.10
    ports:
      - port: 5432
```

Use instead:

```yaml
apiVersion: discovery.k8s.io/v1
kind: EndpointSlice
metadata:
  name: external-db
  labels:
    kubernetes.io/service-name: external-db
addressType: IPv4
endpoints:
  - addresses:
      - 10.0.0.10
ports:
  - port: 5432
```
