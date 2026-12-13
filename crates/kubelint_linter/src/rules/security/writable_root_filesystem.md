## What it does

Reports a container in `containers`, `initContainers` or `ephemeralContainers` whose
`securityContext.readOnlyRootFilesystem` is not `true`, either because it is `false` or
because it is not set. Kubernetes has no pod-level default for this field, so every
container must set it. Containers of Windows pods (`spec.os.name: windows`) are skipped,
because Kubernetes rejects the field there.

`kubelint check --fix --unsafe-fixes` sets the field to `true`, adding
`securityContext` when the container has none. The fix is unsafe because a container
that writes outside its volumes then fails: `nginx` stops at start when it cannot create
its temporary directories under `/var/cache/nginx`. It is not offered when the field or
`securityContext` is written twice or comes from a merge key (`<<`), when the field has a
tag such as `!!bool`, when an anchor or an alias is involved (the edit would change
every user of the anchor), or when the container ends in a block scalar (`|` or `>`).

This rule is off by default: many images write to their own filesystem (caches, PID
files, temporary files) and need extra volumes before they can run read only. Enable it
with `--select KL2009` or in `kubelint.toml`.

## Why it matters

A writable root filesystem lets an attacker who gets code execution in the container
drop tools, change binaries or configuration, and persist until the container
restarts. A read-only root filesystem makes the image immutable at run time, so the
container runs exactly what was built and reviewed. Writes that the application really
needs go to explicit volumes, which also makes them visible in the manifest.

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
    readOnlyRootFilesystem: true
  volumeMounts:
  - name: cache
    mountPath: /var/cache/nginx
  - name: run
    mountPath: /run
volumes:
- name: cache
  emptyDir: {}
- name: run
  emptyDir: {}
```

nginx writes its temporary files under `/var/cache/nginx` and its PID file under
`/run`, so both get an `emptyDir` volume.
