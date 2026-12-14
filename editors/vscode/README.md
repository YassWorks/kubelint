# kubelint for VS Code

Shows the findings of [kubelint](https://github.com/YassWorks/kubelint), a fast, friendly
linter for Kubernetes manifests, in every YAML file as you type, with quick fixes.

The extension starts `kubelint server`, so kubelint must be installed: see
[Getting started](https://github.com/YassWorks/kubelint/blob/main/docs/user/getting-started.md)
and [Editors](https://github.com/YassWorks/kubelint/blob/main/docs/user/editors.md).

## Settings

| Setting | Default | Meaning |
| --- | --- | --- |
| `kubelint.path` | `""` | Path to the `kubelint` executable. When empty, `kubelint` is looked up on `PATH`. |
| `kubelint.trace.server` | `"off"` | Log the messages between VS Code and `kubelint server` in the kubelint output channel. |

The rules come from the `kubelint.toml` that `kubelint check` would use in the workspace
folder, so the editor and CI agree.
