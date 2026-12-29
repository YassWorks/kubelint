## What it does

Reports label keys and values that Kubernetes rejects, in object and pod template
labels, in a pod's `nodeSelector` and in label selectors: those of workloads, Services,
PodDisruptionBudgets, PersistentVolumeClaims, NetworkPolicies and their peers, topology
spread constraints, and the `labelSelector` and `namespaceSelector` of pod affinity and
anti-affinity terms. In a selector, both `matchLabels` and the keys and values of
`matchExpressions` are checked, as are the keys of a node affinity's `matchExpressions`
and the values of its required terms. The API server does not check the values of a
preferred node affinity term.

Fields that hold a label key are checked as keys: the `topologyKey` of a pod affinity
or anti-affinity term, and the `matchLabelKeys` and `mismatchLabelKeys` of a pod
affinity term or topology spread constraint that has a `labelSelector`. Without a
`labelSelector` the API server forbids those lists and does not check their keys. It
accepts any `topologyKey` that is not empty in a topology spread constraint.

Also reports label values that YAML reads as a number or boolean, such as
`version: 1.0` or `canary: true`, with a safe fix that quotes the value as written. An
explicit tag decides before quotes do: `!!str 2` is a string, and `!!int "2"` a number,
which has no fix. A number or boolean in `matchExpressions` values is left to KL1102.

A key or value with a template placeholder (`{{ .Values.tier }}`, `${TIER}`,
`$(TIER)`, `$TIER`) is not checked, because its final text is only known once the
template is rendered.

## Why it matters

Labels are used to select objects, so their syntax is strict. A key is a name of at
most 63 letters, digits, `-`, `_` and `.` that starts and ends with a letter or digit,
with an optional prefix and `/` before it (`app.kubernetes.io/name`, `tier`). The
prefix has lowercase letters, digits, `-` and `.`, at most 253 characters, and each part
between dots starts and ends with a letter or digit. A value follows the same rules as
the name, or is empty. Spaces, `:` and `@` are not allowed in either, and values are
not free text.

Label values must also be strings. An unquoted `1.0` or `true` is a number or a
boolean in YAML, and the API server refuses the object.

## Example

```yaml
metadata:
  labels:
    owner: team@example.com
    version: 1.0
```

Use instead:

```yaml
metadata:
  labels:
    owner: team-example
    version: "1.0"
  annotations:
    owner: team@example.com
```

Free text belongs in annotations, which have no such limits.
