## What it does

Reports a container in `containers`, `initContainers` or `ephemeralContainers` whose
`securityContext.allowPrivilegeEscalation` is not `false`, either because it is `true`
or because it is not set. Kubernetes has no pod-level default for this field, so every
container must set it.

Some containers are skipped because Kubernetes rejects `false` for them: privileged
containers (KL2001 `privileged-container` reports those), containers that add
`CAP_SYS_ADMIN` (written with the prefix: Kubernetes accepts `false` next to
`SYS_ADMIN`), and containers of Windows pods (`spec.os.name: windows`).

`kubelint check --fix --unsafe-fixes` sets the field to `false`, adding
`securityContext` when the container has none. The fix is unsafe because it changes
what the container may do: a process that gains root through a setuid binary such as
`sudo` no longer can. It is not offered when the field or `securityContext` is written
twice or comes from a merge key (`<<`), when the field has a tag such as `!!bool`, when
an anchor or an alias is involved (the edit would change every user of the anchor),
or when the container ends in a block scalar (`|` or `>`).

This rule is off by default: most manifests do not set this field, so it would warn on
nearly every container. Enable it with `--select KL2002` or in `kubelint.toml`.

## Why it matters

`allowPrivilegeEscalation` controls the Linux `no_new_privs` flag. When it is not
`false`, which is the default, a process in the container can gain more privileges than
it started with: a setuid binary such as `sudo` or `su` can turn a compromised
unprivileged process into root inside the container. That is often the first step of a
container escape. The `restricted` Pod Security Standard requires `false`, and almost
no application needs anything else.

## Example

```yaml
containers:
- name: web
  image: nginx:1.27
```

Use instead:

```yaml
containers:
- name: web
  image: nginx:1.27
  securityContext:
    allowPrivilegeEscalation: false
```
