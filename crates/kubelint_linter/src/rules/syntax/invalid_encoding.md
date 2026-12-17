## What it does

Reports each sequence of bytes in a file that does not decode, such as `é` saved as the
single byte `E9` by an editor set to Latin-1 or Windows-1252.

kubelint reads a file as kubectl does: as UTF-16 when it starts with a UTF-16 byte order
mark, as Windows PowerShell 5.1 writes with `>`, and as UTF-8 otherwise. Each sequence
that does not decode becomes the replacement character `�` (U+FFFD), and the rest of the
file is checked as usual. A UTF-16 file that decodes gets no finding, since kubectl reads
it exactly.

## Why it matters

kubectl accepts the file without a word and sends `�` in place of the bytes, so the
cluster stores something else than the file says. A ConfigMap value `café` becomes
`caf�`, and a name or label with an invalid byte is rejected by the API server with a
message that shows `�` instead of the character you typed.

kubelint offers no fix in such a file, since writing its text back would replace the
invalid bytes too.

## Example

A ConfigMap saved in Latin-1, shown here as kubectl reads it:

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: menu
data:
  dessert: caf�
```

Use instead: the same file saved as UTF-8.

```yaml
apiVersion: v1
kind: ConfigMap
metadata:
  name: menu
data:
  dessert: café
```
