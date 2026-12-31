## What it does

Reports an annotation key that the API server rejects, in the object's
`metadata.annotations`, in its pod template's and in the claim templates of its ephemeral
volumes. A key with a template placeholder is not reported, nor a key that YAML reads as
a float or a boolean, which kubectl sends in another spelling. An integer key is checked
as the digits kubectl sends (`-1` is rejected).

## Why it matters

Annotation values are free text, but their keys follow the same syntax as label keys:
an optional prefix, which is a DNS subdomain such as `example.com`, and a `/`, then a
name of at most 63 letters, digits, `-`, `_` and `.` that starts and ends with a letter
or digit. A key with a space, a second `/`, an empty name or a longer name makes the
server reject the whole object (`metadata.annotations: Invalid value: "build date":
name part must consist of alphanumeric characters`).

The server checks the key in lowercase, so `Example.com/Owner` is accepted, although
the same key is invalid as a label key.

The server does not check the annotations of a CronJob's `jobTemplate.metadata` or of a
StatefulSet's `volumeClaimTemplates`, so this rule does not either.

## Example

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: settings
  annotations:
    build date: "2026-12-31"
```

Use instead:

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: settings
  annotations:
    build-date: "2026-12-31"
```
