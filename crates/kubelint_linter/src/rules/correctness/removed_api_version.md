## What it does

Reports an `apiVersion` that the selected Kubernetes version no longer serves for the
object's kind, such as an Ingress in `extensions/v1beta1`, and names the `apiVersion`
that serves it now. The removals come from the
[Kubernetes deprecation guide](https://kubernetes.io/docs/reference/using-api/deprecation-guide/),
which lists the API versions removed from a default API server since Kubernetes 1.16.
It leaves out a few, such as `apps/v1beta2` `ControllerRevision`, which this rule does
not report either.

The rule also reports the alpha and beta versions that a release since Kubernetes 1.35
dropped from its API, such as `networking.k8s.io/v1beta1` `ServiceCIDR` in 1.37. A
server serves those only when they are enabled with `--runtime-config`, so the guide
does not list them. For those, the help names the most stable version of the same group
that the selected Kubernetes version has, so it can differ with `--kubernetes-version`.
An alpha or beta replacement also needs `--runtime-config` to be served. The help says
when the replacement lacks a field of the removed version, gives it another type or
requires a new one.

Some replacements also renamed or moved fields, or changed their defaults, and the help
says so for those kinds. For the versions it lists, the deprecation guide gives the
changes of each kind: an Ingress backend `serviceName` became `service.name`, for
example. Once the `apiVersion` is changed, `unknown-field` (KL1101) reports a field that
the new version does not have.

PodSecurityPolicy has no replacement: Pod Security admission took its place, configured
with the `pod-security.kubernetes.io/enforce` label of a namespace.

## Why it matters

The API server does not know the kind in that version, so `kubectl apply` skips the
object with an error such as
`no matches for kind "Ingress" in version "extensions/v1beta1"`. It applies the other
objects of the file and exits with code 1, so the rest of the release goes out without
it.

## Example

```yaml
apiVersion: extensions/v1beta1
kind: Ingress
metadata:
  name: web
spec:
  backend:
    serviceName: web
    servicePort: 80
```

Use instead:

```yaml
apiVersion: networking.k8s.io/v1
kind: Ingress
metadata:
  name: web
spec:
  defaultBackend:
    service:
      name: web
      port:
        number: 80
```
