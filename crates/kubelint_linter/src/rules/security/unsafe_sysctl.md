## What it does

Reports each sysctl in the pod's `securityContext.sysctls` whose `name` the `baseline`
Pod Security Standard does not allow, in a Pod and in the pod template of every
workload kind. The allowed list follows `--kubernetes-version`: Kubernetes 1.37 adds
`net.ipv4.tcp_slow_start_after_idle` and `net.ipv4.tcp_notsent_lowat` to the twelve
names that 1.35 and 1.36 allow.

A Windows pod (`os.name: windows`) gets no finding: Kubernetes rejects any `sysctls`
there, so remove the field instead.

## Why it matters

A sysctl sets a kernel parameter for the pod. The kubelet admits only sysctls that the
kernel keeps per namespace (most `net.*`, `kernel.sem`, `kernel.shm*`, `kernel.msg*`,
`fs.mqueue.*`), so a pod cannot change the whole node. Many of those are still not
isolated: they raise limits on memory, queues or connections that the pod then takes
from the node and from the pods next to it.

The `baseline` Pod Security Standard allows only a short list of sysctls that are
isolated to the pod, such as `net.ipv4.ip_local_port_range`. A namespace that enforces
it rejects a Pod with any other sysctl (`forbidden sysctls`), and warns about such a
workload. Pod Security admission compares names as written, so
`net/ipv4/tcp_syncookies` is rejected although `net.ipv4.tcp_syncookies` is allowed.

Outside such a namespace, the kubelet still refuses to start a pod whose sysctl is not
in its own safe list or in its `allowedUnsafeSysctls` setting, which takes only
namespaced sysctls, and the pod fails with `SysctlForbidden`.

## Example

```yaml
spec:
  securityContext:
    sysctls:
    - name: net.core.somaxconn
      value: "1024"
  containers:
  - name: web
    image: example/web:1.4
```

Use instead a sysctl that `baseline` allows, when one does what you need:

```yaml
spec:
  securityContext:
    sysctls:
    - name: net.ipv4.ip_local_port_range
      value: "1024 65000"
  containers:
  - name: web
    image: example/web:1.4
```

or remove the sysctl.
