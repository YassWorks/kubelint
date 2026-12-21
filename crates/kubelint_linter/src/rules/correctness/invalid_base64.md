## What it does

Reports a string that is not valid base64 in a field the API server decodes as base64:
the values of Secret `data` and ConfigMap `binaryData`, and fields such as a webhook's
`caBundle`. Valid base64 uses the letters, digits, `+` and `/`, comes in groups of four
characters, and pads the last group with `=`. Line breaks are skipped, so a value
written as a block scalar over several lines is fine.

A value that is valid base64 but was meant as plain text, such as `password: "1234"`,
is not reported: the server stores it as other bytes without a word.

## Why it matters

The API server cannot decode the object and rejects all of it, with an error such as
`illegal base64 data at input byte 4`, which names neither the field nor the key.

## Example

```yaml
apiVersion: v1
kind: Secret
metadata:
  name: db
data:
  password: hello world
```

Use instead:

```yaml
apiVersion: v1
kind: Secret
metadata:
  name: db
stringData:
  password: hello world
```

or the base64 of the value in `data`:

```yaml
apiVersion: v1
kind: Secret
metadata:
  name: db
data:
  password: aGVsbG8gd29ybGQ=
```
