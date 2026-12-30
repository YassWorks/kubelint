## What it does

Reports a value outside the set that the Kubernetes API server accepts for its field.
It checks:

- the `imagePullPolicy` of a container, an init container or an ephemeral container:
  `Always`, `IfNotPresent` or `Never`;
- the `terminationMessagePolicy` of a container, an init container or an ephemeral
  container: `File` or `FallbackToLogsOnError`;
- the `restartPolicy` of a pod: `Always`, `OnFailure` or `Never`;
- the `restartPolicy` of a container or an init container: `Always`, `OnFailure` or
  `Never`;
- the `dnsPolicy` of a pod: `ClusterFirst`, `ClusterFirstWithHostNet`, `Default` or
  `None`;
- the `protocol` of a container port, a Service port, an Endpoints port or an
  EndpointSlice port: `TCP`, `UDP` or `SCTP`;
- the `mountPropagation` of a volume mount: `None`, `HostToContainer` or
  `Bidirectional`;
- the `type` of a Service: `ClusterIP`, `NodePort`, `LoadBalancer` or `ExternalName`;
- the `externalTrafficPolicy` and `internalTrafficPolicy` of a Service: `Cluster` or
  `Local` (the server accepts an `externalTrafficPolicy` only on a Service reachable
  from outside the cluster, such as a NodePort or LoadBalancer one);
- the `ipFamilyPolicy` of a Service: `SingleStack`, `PreferDualStack` or
  `RequireDualStack`;
- the `sessionAffinity` of a Service: `None` or `ClientIP`.

An empty string is reported only where the API server has no default for it: a
`mountPropagation`, an `internalTrafficPolicy`, an `ipFamilyPolicy` or the `protocol`
of an EndpointSlice port. Elsewhere the server accepts `""`, and replaces it with the
default where the field has one.

The `restartPolicy` of a pod template is checked against the values its kind accepts:
only `Always` in a Deployment, StatefulSet, DaemonSet, ReplicaSet or
ReplicationController, only `OnFailure` or `Never` in a Job or a CronJob, and only
`Never` in a Job or a CronJob whose Job spec has a `podFailurePolicy`, even an empty
one (`podFailurePolicy: {}`). A PodTemplate accepts all three. An empty value is not
reported, as the API server replaces it with the default. In a Job or a CronJob that
default, `Always`, is rejected, which KL1103 reports.

An empty container `restartPolicy` is reported, as the server rejects it. An ephemeral
container is skipped: the server refuses ephemeral containers on create, and forbids a
`restartPolicy` on one.

The values are case sensitive, so `always` and `Tcp` are reported, with the value
that was probably meant. The API schema does not list these values, so the rule reads
them from a table kept with kubelint.

## Why it matters

The API server rejects the whole object with an error such as
`spec.containers[0].imagePullPolicy: Unsupported value: "always"`.

## Example

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: web
spec:
  containers:
    - name: web
      image: nginx:1.27
      imagePullPolicy: always
      ports:
        - containerPort: 80
          protocol: tcp
```

Use instead:

```yaml
apiVersion: v1
kind: Pod
metadata:
  name: web
spec:
  containers:
    - name: web
      image: nginx:1.27
      imagePullPolicy: Always
      ports:
        - containerPort: 80
          protocol: TCP
```
