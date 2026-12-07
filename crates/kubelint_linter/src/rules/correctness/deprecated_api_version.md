## What it does

Reports a kind that the selected Kubernetes version still accepts but has deprecated,
and names what to use instead. Today that is the `v1` `Endpoints` kind, deprecated in
Kubernetes 1.33 in favor of `discovery.k8s.io/v1` `EndpointSlice`.

The rule lists only what a default API server warns about. An alpha or beta version
that a cluster has to enable is not reported yet.

## Why it matters

The API server accepts the object with a warning such as
`Warning: v1 Endpoints is deprecated in v1.33+; use discovery.k8s.io/v1 EndpointSlice`.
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
