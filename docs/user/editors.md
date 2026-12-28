# Editors

`kubelint server` runs kubelint as a language server, so an editor shows its findings
while you type and offers its fixes as quick fixes. It uses the rules that
`kubelint check` would use in the workspace folder: the `kubelint.toml` or
`.kubelint.toml` found from the folder upwards ([configuration](configuration.md)), or
from the file's own directory for a file outside every workspace folder. When a
configuration file inside a workspace folder changes on disk, the server reads it again
and lints the open files with it, in every client that watches files for a server
(`workspace/didChangeWatchedFiles`), as VS Code does. For a configuration file outside
the workspace folders, or in a client that does not watch files, restart the server to
apply the change (in VS Code, **Developer: Reload Window**; in Neovim 0.12 or later,
`:lsp restart`; in Neovim 0.11, restart Neovim).

The server comes with the `kubelint` binary, which the VS Code extension includes. For
any other editor, [install kubelint](getting-started.md#install) first. The server is in
kubelint v0.30.0 and later, its quick fixes in the releases after v0.30.0, and its
[fix all](#fix-all) action in the releases after v0.34.0.

## VS Code

Install **kubelint** from the
[Visual Studio Marketplace](https://marketplace.visualstudio.com/items?itemName=yassworks.kubelint),
or from a terminal:

```sh
code --install-extension yassworks.kubelint
```

It needs VS Code 1.91 or later. VS Code picks the file for your platform and keeps the
extension, with the kubelint inside it, up to date.

The extension lints every YAML file and every untitled YAML document. It runs the first
of these:

1. The executable `kubelint.path` names, when it is set.
2. The kubelint inside the extension.
3. `kubelint` from your `PATH`, when the extension has none inside.

The editor and your terminal can therefore use different versions. To use one version in
both, set `kubelint.path` to your own executable. The kubelint output channel names the
executable in use.

| Setting | Default | Meaning |
| --- | --- | --- |
| `kubelint.path` | `""` | Path to the `kubelint` executable. When empty, the extension uses its own copy, or `kubelint` from your `PATH` if it has none. |
| `kubelint.trace.server` | `"off"` | Log the messages between VS Code and `kubelint server` in the kubelint output channel: `off`, `messages` or `verbose`. |

### Without the Marketplace

Every [GitHub Release](https://github.com/YassWorks/kubelint/releases) after v0.43.0 has
the extension attached, one file per platform:

| Platform | x86-64 | ARM64 |
| --- | --- | --- |
| Windows | `kubelint-win32-x64.vsix` | `kubelint-win32-arm64.vsix` |
| macOS | `kubelint-darwin-x64.vsix` (Intel) | `kubelint-darwin-arm64.vsix` (Apple silicon) |
| Linux | `kubelint-linux-x64.vsix` | `kubelint-linux-arm64.vsix` |
| Alpine Linux | `kubelint-alpine-x64.vsix` | `kubelint-alpine-arm64.vsix` |

`kubelint.vsix` is the extension without kubelint inside, for any other platform: install
kubelint yourself to use it. For a project in WSL, in a container or on an SSH host, take
the file for that system and install it from a VS Code window connected to it.

Download the file for your platform, then install it:

```sh
curl -fsSLO https://github.com/YassWorks/kubelint/releases/latest/download/kubelint-linux-x64.vsix
code --install-extension kubelint-linux-x64.vsix
```

Or, in VS Code, open the Extensions view, choose **Install from VSIX...** in its `...`
menu and pick the downloaded file. VS Code does not update an extension installed from a
file by default: install the file of the newer release the same way.

## Other editors

Any editor with a Language Server Protocol client can run kubelint. Configure it to
start this command for YAML files, speaking over standard input and output:

```sh
kubelint server
```

The server looks for `kubelint.toml` from the workspace folders the client sends
(`workspaceFolders`), or, for a file outside them, from the file's directory. It needs
no initialization options.

### Neovim

With Neovim 0.11 or later, in `init.lua`:

```lua
vim.lsp.config("kubelint", {
  cmd = { "kubelint", "server" },
  filetypes = { "yaml" },
  root_markers = { "kubelint.toml", ".kubelint.toml", ".git" },
  capabilities = { workspace = { didChangeWatchedFiles = { dynamicRegistration = true } } },
})
vim.lsp.enable("kubelint")
```

The `capabilities` line lets the server watch `kubelint.toml`: Neovim on Linux does not
watch files for a server unless a configuration asks for it. There, Neovim uses
`inotifywait` (from inotify-tools) when it is installed, and otherwise watches every
directory below the root itself, which can be slow in a large tree. Leave the line out
to restart the server after a change instead.

The findings appear as diagnostics, and `vim.lsp.buf.code_action()` (`gra`) lists the
quick fixes of the finding under the cursor.

## Quick fixes

For each finding, the editor offers:

- its fix, if the rule has one: `Fix non-string-env-value (KL1009)`. An unsafe fix says
  so in its title, `Fix privilege-escalation-allowed (KL2002, unsafe)`, since the editor
  applies it with one click. [Autofix](autofix.md#safe-and-unsafe-fixes) says what makes
  a fix unsafe;
- a comment that silences the rule on that line:
  `Disable non-string-env-value (KL1009) for this line` adds
  `# kubelint-disable-next-line KL1009` above it ([suppressions](suppressions.md)). It
  is not offered where the comment would not work, such as KL0001 or a line that
  continues a string of several lines.

## Fix all

The source action `source.fixAll.kubelint`, titled
`Fix every finding with a safe fix (kubelint)`, applies every safe fix of the file at
once, as `kubelint check --fix` does ([autofix](autofix.md)). Unsafe fixes stay quick
fixes, one at a time. The action is offered when at least one finding has a safe fix,
and not for a file whose fixes fail.

In VS Code, run **Source Action...** from the command palette, or apply it on every save
in `settings.json`:

```json
"[yaml]": {
  "editor.codeActionsOnSave": { "source.fixAll.kubelint": "explicit" }
}
```

In Neovim:

```lua
vim.lsp.buf.code_action({ context = { only = { "source.fixAll" } }, apply = true })
```
