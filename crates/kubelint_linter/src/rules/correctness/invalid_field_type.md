## What it does

Reports a value whose type the Kubernetes API schema does not accept for its field: a
quoted number for `replicas`, a number for `image`, a single string for `args`, a
mapping where a list belongs. It types values with the YAML 1.1 rules `kubectl` uses,
so `yes` and `on` are booleans and `0x10` is a number. An explicit tag decides before
quotes do: `!!str 8080` is a string, and `!!int "3"` an integer. An integer field also
takes a whole number written as a float, such as `1.0`. Most integer fields hold 32
bits (`replicas`, `containerPort`), so a number below `-2147483648` or above
`2147483647` is reported there.

Env var values, label values and resource quantities have rules of their own (KL1009,
KL1010 and KL1007), so this rule leaves those scalars to them.

A number or boolean where a string belongs has a safe fix that quotes it as written,
except under an explicit tag, which quotes do not change, and in a field the server
reads as base64 (Secret `data`, ConfigMap `binaryData`) or as a time
(`creationTimestamp`). There quotes are not enough: `password: "1234"` in a
Secret is base64 for other bytes, so write the base64 of the text, or use `stringData`.

## Why it matters

The API server cannot decode the object and rejects all of it with an error such as
`json: cannot unmarshal string into Go struct field DeploymentSpec.spec.replicas of
type int32`. Only one such value is named, so fixing one can reveal the next.

## Example

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: "3"
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          args: --verbose
```

Use instead:

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: 3
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          args: [--verbose]
```
