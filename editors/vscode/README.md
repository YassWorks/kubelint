# kubelint for VS Code

Shows the findings of [kubelint](https://github.com/YassWorks/kubelint), a fast, friendly
linter for Kubernetes manifests, in every YAML file as you type, with quick fixes.

Install the extension and open a Kubernetes YAML file. There is nothing else to set up:
kubelint is included.

## What you get

- Findings as you type, with the rules `kubelint check` would use: the extension reads
  your `kubelint.toml`, so the editor and CI agree.
- A quick fix for each finding whose rule has one.
- A quick fix that silences a rule on one line.
- Every safe fix on save, with this in `settings.json`:

```json
"[yaml]": {
  "editor.codeActionsOnSave": { "source.fixAll.kubelint": "explicit" }
}
```

[Editors](https://github.com/YassWorks/kubelint/blob/main/docs/user/editors.md) explains
each of these.

## Settings

| Setting | Default | Meaning |
| --- | --- | --- |
| `kubelint.path` | `""` | Path to the `kubelint` executable. When empty, the extension uses its own copy, or `kubelint` from your `PATH` if it has none. |
| `kubelint.trace.server` | `"off"` | Log the messages between VS Code and `kubelint server` in the kubelint output channel. |

The kubelint output channel names the executable in use.

## Platforms

kubelint is included on Windows, macOS and Linux (Alpine too), x86-64 and ARM64. On any
other platform,
[install kubelint](https://github.com/YassWorks/kubelint/blob/main/docs/user/getting-started.md#install)
yourself.
