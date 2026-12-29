## What it does

Reports a Service whose `selector` matches none of the pods defined in the same file, when
the file has the workload that the Service was probably written for. That is a Pod,
Deployment, StatefulSet, DaemonSet, ReplicaSet or ReplicationController in the same
namespace that no Service selects. Its pods have every label key of the selector, but at
least one label has another value, and one of these ties it to the Service:

- it has the name of the Service;
- its name is one of the values that differ (`app: web` and a Deployment called `web`);
- the values differ by a typo (`app: fronted` and `app: frontend`): one character when the
  selected value has three to five, two when it has more. Values that differ only in digits
  (`api-v1` and `api-v2`) are not a typo, and neither is a value that the Service's own name
  contains.

The finding shows the label that differs.

The pods of a Service can also be defined in another file, so the rule skips a file with an
object that can add pods or labels:

- a custom resource, because an operator can create pods from it;
- a Deployment or other controller without template labels, because it is then a patch for
  another file;
- a label that is a template placeholder such as `${APP}`.

A selector with a label that the pod template lacks is not reported either. A controller, a
tool such as Kustomize or the program in the pod can add the label, as with
`statefulset.kubernetes.io/pod-name`. A Service without a selector and an `ExternalName`
Service are skipped, because they do not select pods.

## Why it matters

Kubernetes accepts a Service that selects no pods, and it reports no error. The Service has
no endpoints, so nothing can connect through it, while the pods behind it run and look
healthy.

## Example

```yaml
apiVersion: v1
kind: Service
metadata:
  name: web
spec:
  selector:
    app: wbe
  ports:
    - port: 80
---
apiVersion: apps/v1
kind: Deployment
metadata:
  name: web
spec:
  selector:
    matchLabels:
      app: web
  template:
    metadata:
      labels:
        app: web
    spec:
      containers:
        - name: web
          image: nginx:1.27
```

Use instead, for the Service:

```yaml
apiVersion: v1
kind: Service
metadata:
  name: web
spec:
  selector:
    app: web
  ports:
    - port: 80
```
