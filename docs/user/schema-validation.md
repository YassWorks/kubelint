# Schema validation

kubelint checks every built-in object against the API schema of one Kubernetes version,
the schema that the API server of that version publishes. It needs no cluster: the
schemas of the supported versions are inside the binary.

## Choosing the Kubernetes version

Check against the minor version your cluster runs. `kubectl version` prints it as the
`Server Version` (`v1.36.4` means `1.36`):

```bash
kubelint check --kubernetes-version 1.36 .
```

Or set it once for the repository in `kubelint.toml`:

```toml
[lint]
kubernetes-version = "1.36"
```

- The supported versions are the latest four minor releases: 1.34, 1.35, 1.36 and 1.37.
  The default is the latest. [Configuration](configuration.md#kubernetes-version) has
  the details of the flag and the key.
- A field added after your version is an error for your cluster, so linting with a newer
  version than the cluster runs hides those errors. Linting with the cluster's version
  catches them: with `--kubernetes-version 1.34`, a pod's `schedulingGroup` (added in
  1.36) gets KL1101 with the help that it exists in later versions. Linting with an
  older version than the cluster reports such fields although the cluster accepts them.
- When the same manifests go to clusters of several versions, run kubelint once per
  version. The oldest catches fields that are too new, and the newest catches removed
  and deprecated APIs.

## What it checks

| Rule | Reports |
| --- | --- |
| [KL1101](../rules/KL1101.md) `unknown-field` | A field the schema does not have, often a typo, with the field that was probably meant. |
| [KL1102](../rules/KL1102.md) `invalid-field-type` | A value of the wrong type, such as `replicas: "2"`, or a number outside the 32 bits of most integer fields and ports, such as `replicas: 3000000000`. |
| [KL1103](../rules/KL1103.md) `missing-required-field` | A field the API server requires, such as a container port without `containerPort`. |
| [KL1104](../rules/KL1104.md) `removed-api-version` | An `apiVersion` the version no longer serves, such as `extensions/v1beta1` for an Ingress. |
| [KL1105](../rules/KL1105.md) `deprecated-api-version` | A kind the version accepts with a deprecation warning, such as `v1` `Endpoints`, or an alpha or beta `apiVersion` it deprecated, such as `resource.k8s.io/v1beta1` from 1.35. |
| [KL1106](../rules/KL1106.md) `invalid-enum-value` | A value outside the allowed set, such as `imagePullPolicy: always`. |
| [KL1107](../rules/KL1107.md) `invalid-base64` | A value that is not valid base64 in a field that holds base64, such as plain text in Secret `data`. |

All seven are on by default. For this Deployment:

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  replicas: "2"
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          imagePullPolicy: always
          ports:
            - protocol: TCP
          livenessProbe:
            httpGet: {path: /, port: 80}
            initalDelaySeconds: 5
```

`kubelint check --select KL11` reports four errors, each at its own line. The first line
of each finding is:

```text
error[KL1102]: `spec.replicas` of Deployment `web` must be a 32-bit integer, not a string
error[KL1106]: `spec.template.spec.containers[0].imagePullPolicy` of Deployment `web` cannot be `always`
error[KL1103]: Deployment `web` has no `spec.template.spec.containers[0].ports[0].containerPort`
error[KL1101]: Deployment `web` has no field `spec.template.spec.containers[0].livenessProbe.initalDelaySeconds` in Kubernetes 1.37
```

The API server needs three tries to report the same mistakes. It stops at the string
`replicas` first (`cannot unmarshal string`), then at the unknown field
(`strict decoding error`), and reports the missing `containerPort` and the pull policy
only once both are fixed.

## What it does not check

Schema validation catches the mistakes the API schema describes. The API server checks
more than that, and some of it is out of reach for a static tool.

- **Custom resources.** An object whose `apiVersion` and `kind` are not built into
  Kubernetes, such as a cert-manager `Certificate`, is not checked, so a typo in its
  fields gets no finding. Schemas from your own CustomResourceDefinitions are planned
  after M4.
- **Rules written in the API server's code.** The schema says which fields exist and
  their types, not every rule about their values. An empty `selector: {}` on a
  Deployment is rejected by the server and not reported. Other rules cover some of these
  checks: label syntax (KL1010), resource quantities (KL1007), selectors that match the
  pod template (KL1005).
- **Required fields beyond a checked list.** KL1103 reports only the fields the server
  is known to reject when missing, because the schema's list of required fields is not
  what the server enforces. It also reports fields that no schema marks as required
  but the server does: a missing or null `spec` on the workload, Service, storage,
  Ingress and CustomResourceDefinition kinds, the pod `template` of a ReplicaSet and the
  pod `spec` of every pod template, the CronJob `jobTemplate.spec`, the `restartPolicy`
  of a Job or CronJob pod template, the `scaleTargetRef.apiVersion` of a
  HorizontalPodAutoscaler and the `ports` of a Service that is not headless. The
  [rule page](../rules/KL1103.md) lists them all. An empty string or list in one of
  these fields, such as `name: ""`, counts as missing.
- **Allowed values beyond a checked list.** KL1106 checks a container's
  `imagePullPolicy`, a pod `restartPolicy` (by kind for a pod template, and by
  `podFailurePolicy` in a Job or CronJob), a container `restartPolicy` from 1.35 (1.34
  drops an unknown one), the `protocol` of a port, a volume mount's
  `mountPropagation`, and the Service `type`, traffic policies, `ipFamilyPolicy` and
  `sessionAffinity`. Other fields with a fixed set of values, such as `dnsPolicy`, are
  not checked yet.
- **Whether a group version is served.** An alpha or beta API that a cluster must enable
  is checked like any other, although a default API server does not serve it.
- **Everything that needs the cluster:** admission webhooks, policies, quotas, objects
  that must already exist, and names already taken.

For those, `kubectl apply --dry-run=server` against a real cluster remains the final
check. kubelint finds the schema mistakes earlier, all at once, without a cluster.
