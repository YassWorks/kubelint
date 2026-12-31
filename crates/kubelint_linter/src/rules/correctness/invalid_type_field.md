## What it does

Reports an `apiVersion` or `kind` whose value is not a string: a number, a boolean, a
mapping or a list. It also reports a `kind` that differs only in case from a kind of
its API group in the selected Kubernetes version, such as `kind: configmap`, with a fix
that writes the kind as Kubernetes spells it when the value is plain text.

A null or empty value is reported by KL1001 and KL1002 instead. A value that is not a
string is not reported on a document without `metadata` whose kind is not built in,
which is more likely the configuration of another tool than a Kubernetes object:
Grafana's provisioning files start with `apiVersion: 1`. The case of a custom resource kind is not checked, because
the schemas do not know it. The kinds come from the selected `--kubernetes-version`, so
a kind that only later versions serve is checked only with them.

## Why it matters

kubectl reads `apiVersion` and `kind` before anything else, to find where to send the
object, and both must be strings. YAML reads an unquoted `1` as a number and `yes` as a
boolean, so kubectl stops before it sends anything (`apiVersion isn't string type`,
`kind isn't string type`).

Kind names are case sensitive. kubectl finds the resource of an all-lowercase kind, and
the server then rejects it (`no kind "configmap" is registered for version "v1"`). Any
other spelling is not found at all (`no matches for kind "DEPLOYMENT" in version
"apps/v1"`).

## Example

```yaml
apiVersion: v1
kind: configmap
metadata:
  name: settings
data:
  mode: fast
```

Use instead:

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: settings
data:
  mode: fast
```
