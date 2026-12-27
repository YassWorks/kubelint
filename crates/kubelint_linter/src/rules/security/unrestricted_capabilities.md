## What it does

Reports every container, init container and ephemeral container whose
`securityContext.capabilities.drop` does not include `ALL`, in a Pod or in the pod
template of a workload. It also reports each capability in `capabilities.add` that the
`baseline` Pod Security Standard allows but `restricted` does not: anything other than
`NET_BIND_SERVICE`, such as `CHOWN` or `SETUID`.

This is the `restricted` Pod Security check `capabilities_restricted`, which the
`baseline` standard does not make. The rule is off by default: select it by name or code
(`--select KL2019`) on a cluster that enforces `restricted`.

## Why it matters

A container starts with the capabilities its runtime grants by default: Docker grants
14, among them `CHOWN`, `DAC_OVERRIDE`, `SETUID` and `NET_RAW`. Most applications need
none of them, and each one is a privilege a compromised process can use: `NET_RAW` lets
it craft packets on the pod network, `SETUID` lets it change its user. Dropping `ALL`
removes them, and adding back only `NET_BIND_SERVICE` still lets a process listen on a port
below 1024.

The `restricted` Pod Security Standard requires `drop: [ALL]` and allows adding only
`NET_BIND_SERVICE`. A namespace that enforces it rejects such a Pod (`unrestricted
capabilities`), and warns about such a workload. Pod Security compares names exactly, so
`drop: [all]` does not count as `ALL`.

A capability that `baseline` forbids, such as `SYS_ADMIN`, is reported by KL2006
`dangerous-capability` instead. Only a Linux pod is reported, one without `os` or with
`os.name: linux`: a Windows pod (`os.name: windows`) may not set `capabilities`, and
`restricted` exempts it from this check.

## Example

```yaml
spec:
  containers:
  - name: web
    image: example/web:1.4
    securityContext:
      capabilities:
        add: [CHOWN]
```

Use instead:

```yaml
spec:
  containers:
  - name: web
    image: example/web:1.4
    securityContext:
      capabilities:
        drop: [ALL]
```
