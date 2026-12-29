## What it does

Reports a container environment variable whose `value` is not a string once YAML has
read it: an unquoted number such as `8080` or `1.10`, or a boolean such as `true`, `yes`
or `off`. An explicit tag decides before quotes do: `!!str 8080` is a string, and
`!!int "8080"` a number. The safe fix that quotes the value is not offered under a tag.

## Why it matters

Environment variable values are strings in the Kubernetes API. Kubernetes reads YAML
with YAML 1.1 rules, where unquoted `8080` is a number and `yes`, `on` and `off` are
booleans, and it refuses to turn them into strings: the API server rejects the
object with a `json: cannot unmarshal` error that names the `value` field of an env var
and says it found a number or a bool where a string belongs. Tools that do
convert can change the value on the way, for example `1.10` to `1.1` or `0755` to `493`.

## Example

```yaml
env:
- name: PORT
  value: 8080
- name: DEBUG
  value: yes
```

Use instead:

```yaml
env:
- name: PORT
  value: "8080"
- name: DEBUG
  value: "yes"
```
