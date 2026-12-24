## What it does

Reports a `metadata.name` or `metadata.generateName` that is not valid for the object's
kind, and a `metadata.namespace` that is not a valid namespace name.

Names are checked for the built-in kinds whose name rules kubelint knows: the common
ones such as Deployment, Service, Namespace and the RBAC kinds, and others such as Node,
RuntimeClass, EndpointSlice and the `resource.k8s.io` kinds. Kinds whose names follow
other rules are not checked: a core Event or Binding, the review kinds (TokenReview,
SubjectAccessReview and the rest), APIService, IPAddress, StorageVersion,
LeaseCandidate and ClusterTrustBundle. The names of custom resources are not checked
yet. Their namespace is.

The namespace is not checked on a cluster-scoped kind (Namespace, ClusterRole,
Node, RuntimeClass and so on), because the API server ignores it there. kubelint knows
the scope of every built-in kind. For any other kind, such as a custom resource, whose
scope is in its definition, the namespace is checked.

A `generateName` is the start of a name: the server adds 5 random characters, so it may
end with `-` and is checked with the same format as the name. The `-` does not count
towards the length. When the object has no `name`, the server also checks the name it
generates (the first 58 characters of the prefix and 5 more), so `a.-` fails there.

A name, `generateName` or namespace with a template placeholder (`{{ .Values.name }}`,
`${NAME}`, `$(NAME)`, `$NAME`) is not reported, because its final text is only known
once the template is rendered.

## Why it matters

Kubernetes uses names in DNS records, URLs and file paths, so it restricts them. The API
server rejects a name that breaks the rules below, so names like `My_App` or `web.` fail
at apply time. Uppercase letters and underscores are the usual culprits.

| Kind | Allowed names |
| --- | --- |
| Most kinds | Lowercase letters, digits, `-` and `.`, at most 253 characters. Each part between dots starts and ends with a letter or digit. |
| Namespace, StatefulSet | Lowercase letters, digits and `-`, at most 63 characters, starting and ending with a letter or digit. No dots. |
| Service | The same as a Namespace. Before Kubernetes 1.36, it must also start with a letter. |
| CronJob | The same as most kinds, and at most 52 characters. Without a `name`, a `generateName` has at most 47. |
| Job | The same as most kinds, and at most 63 characters unless `spec.manualSelector` is `true`. |
| Role, ClusterRole, RoleBinding, ClusterRoleBinding, PodDisruptionBudget, CertificateSigningRequest | Any name except `.` and `..`, without `/` or `%`, so `system:controller:foo` is fine. |

The checks follow the version set with `--kubernetes-version` or the
`kubernetes-version` config key (the latest by default) where the API server changed. A
Service name or prefix that starts with a digit is accepted from Kubernetes 1.36 and
reported before. When the object also has a `name`, a ReplicationController prefix with
invalid characters is reported only for 1.34, because later versions do not check it
then.

## Example

```yaml
kind: Deployment
metadata:
  name: My_App
```

Use instead:

```yaml
kind: Deployment
metadata:
  name: my-app
```
