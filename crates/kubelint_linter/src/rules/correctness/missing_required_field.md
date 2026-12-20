## What it does

Reports a field that the Kubernetes API server rejects an object without. It checks a
list of fields that the API schema marks as required and that the server's own
validation rejects when they are missing, null or empty:

- the `selector` of a Deployment, ReplicaSet, StatefulSet or DaemonSet;
- the pod `template` of a Deployment, StatefulSet, DaemonSet or Job;
- the `containers` of a pod, and the `name` of a container or an init container;
- the `containerPort` of a container port, and the `port` of a Service port;
- the `schedule` and `jobTemplate` of a CronJob;
- the `scaleTargetRef` and `maxReplicas` of a HorizontalPodAutoscaler, and the `kind`
  and `name` of its `scaleTargetRef`;
- the `spec` of a Pod, Deployment, StatefulSet, DaemonSet, ReplicaSet,
  ReplicationController, Job, CronJob, HorizontalPodAutoscaler, Service,
  PersistentVolumeClaim, PersistentVolume, Ingress, IngressClass, VolumeAttachment or
  CustomResourceDefinition, which no schema marks as required;
- the other fields the server requires and no schema marks as required: the pod
  `template` of a ReplicaSet, ReplicationController or PodTemplate, the pod `spec` of
  every pod template, the `spec` of a CronJob's `jobTemplate`, the `apiVersion` of a
  HorizontalPodAutoscaler's `scaleTargetRef`, the `restartPolicy` of the pod template of
  a Job or CronJob, which the server defaults to `Always`, a value a Job rejects, and the `ports` of a Service
  that is not headless (`clusterIP: None`) or of type `ExternalName`.

A null list item counts as an empty mapping, as the API server reads it, so
`containers: [~]` has a container without a name. A null field (`spec: ~`, `spec:`)
counts as a missing one. An empty string or list (`name: ""`, `containers: []`,
`ports: []`) is reported too, as the server reads it like a missing value. An empty
value of the wrong type, such as `spec: ""`, is left to KL1102. A nested field is
checked only when the mappings that hold it are written, so a missing pod `template` is
reported once, not again for its `spec`.

The schema also marks fields as required that the server accepts when they are missing,
such as the `served` flag of a CustomResourceDefinition version, which then reads as
`false`. Those are not reported.

## Why it matters

The API server rejects the whole object with an error such as
`spec.selector: Required value` or `spec.containers[0].name: Required value`, so
nothing is created or updated. Without a `spec`, it names the first fields the `spec`
needs, such as `spec.containers: Required value` for a Pod. A Service port without
`port` is rejected as `spec.ports[0].port: Invalid value: 0`.

## Example

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - image: nginx:1.27
          ports:
            - protocol: TCP
```

Use instead:

```yaml
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  selector:
    matchLabels: {app: web}
  template:
    metadata:
      labels: {app: web}
    spec:
      containers:
        - name: web
          image: nginx:1.27
          ports:
            - containerPort: 80
              protocol: TCP
```
