## What it does

Reports every volume of a Pod, or of the pod template of a workload, whose type the
`restricted` Pod Security Standard forbids: a type other than `configMap`, `csi`,
`downwardAPI`, `emptyDir`, `ephemeral`, `image`, `persistentVolumeClaim`, `projected` and
`secret`. These are the network and cloud disks written into the pod (`nfs`, `iscsi`,
`cephfs`, `awsElasticBlockStore`, `azureFile`...) and `gitRepo`.

This is the `restricted` Pod Security check `restrictedVolumes`, which the `baseline`
standard does not make. The rule is off by default: select it by name or code
(`--select KL2020`) on a cluster that enforces `restricted`.

## Why it matters

A volume written into the pod carries its connection details with it: the server and
path of an NFS export, the portal of an iSCSI target, the monitors of a Ceph cluster.
Whoever can create a pod then chooses the storage the node mounts, with no
PersistentVolume that an administrator created in between. A `persistentVolumeClaim`
keeps those details in a PersistentVolume, and a `csi` volume goes through a driver the
cluster installed. Many of these types are also obsolete: the server warns that
`glusterfs`, `rbd`, `flocker` and others are non-functional, and the kubelet refuses
`gitRepo`, which runs `git` on the node, unless the `GitRepoVolumeDriver` feature gate is
on, which it is not by default from 1.33 and cannot be from 1.36.

The `restricted` Pod Security Standard allows only the types listed above. A namespace
that enforces it rejects such a Pod (`restricted volume types`), and warns about such a
workload. The check applies to Windows pods too.

A `hostPath` volume is reported by KL2005 `host-path-volume` instead. A volume that names
a type with a null value (`nfs: ~`) has no type, and the server makes it an `emptyDir`.

## Example

```yaml
spec:
  containers:
  - name: web
    image: nginx:1.27
    volumeMounts:
    - {name: shared, mountPath: /srv}
  volumes:
  - name: shared
    nfs:
      server: nfs.example.com
      path: /exports/web
```

Use instead:

```yaml
spec:
  containers:
  - name: web
    image: nginx:1.27
    volumeMounts:
    - {name: shared, mountPath: /srv}
  volumes:
  - name: shared
    persistentVolumeClaim:
      claimName: shared
```
