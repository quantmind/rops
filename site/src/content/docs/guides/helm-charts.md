---
title: Helm charts
description: List the Helm charts of a repository in one file and deploy them by name
---

A [Helm chart](https://helm.sh/docs/topics/charts/) is a package with the
Kubernetes resources of a service. `rops` keeps the list of the charts you deploy
in one file, `charts.yaml`, and deploys each of them by its name.

This guide deploys a service called `web` to an EKS cluster, with encrypted
secrets and a public address on [Metablock](https://metablock.io).

## Before you start

You need `helm`, the `aws` command signed in to the account of the cluster, and
[`sops`](https://getsops.io) for the secrets. `rops` can install `helm` and
`sops`:

```bash
rops tools update helm
rops tools update sops
```

## Set the clusters

The `[charts]` section of `rops.toml` has the EKS cluster of each environment and
the location of the files:

```toml
[charts]
config = "charts/charts.yaml"
vars = "deploy"
default_namespace = "services"
envs = { prod = "my-prod-cluster", stage = "my-stage-cluster" }
```

The files of this guide are then:

```
rops.toml
charts/
  charts.yaml           the list of the charts
  web/                  a chart of this repository
deploy/
  prod/
    values.yaml         values of every chart in prod
    secrets.yaml        secrets of every chart in prod, encrypted
    web/
      values.yaml       values of web in prod
      secrets.yaml      secrets of web in prod, encrypted
  stage/
    ...
```

## List the charts

Each entry of `charts.yaml` is a chart. Its key, such as `web`, is the name you give
to `rops charts deploy`:

```yaml
# a chart of this repository
web:
  chart: ./charts/web
  description: The website

# a chart of a Helm repository
metrics-server:
  chart: metrics-server/metrics-server
  namespace: kube-system
  helm-repos:
    metrics-server: https://kubernetes-sigs.github.io/metrics-server/
```

The path of a chart is relative to the directory where you run `rops`, not to the
directory of `charts.yaml`.

| Field | Default | |
| --- | --- | --- |
| `chart` | required | Path of the chart, or `<repository>/<chart>` for a chart of a Helm repository |
| `namespace` | `default_namespace` | Kubernetes namespace of the chart |
| `description` | | Text shown by `rops charts list` |
| `helm-repos` | | Helm repositories to add before the deploy, address by name |
| `git-repos` | | Git repositories to clone before the deploy, address by name |
| `alias` | the name of the entry | First part of the name of the Helm release |
| `append-namespace` | `true` | Add the namespace to the name of the release |
| `shared-vars` | `true` | Pass the values and secrets of the environment to the chart |
| `block` | | Metablock block of the service |

Check the list:

```bash
rops charts list
```

### The name of the release

The Helm release is called `<name>-<namespace>`, so `web` in the namespace
`services` is the release `web-services`. Set `alias` to change the first part,
and `append-namespace: false` to leave the namespace out.

Set both before the first deploy. Helm does not rename a release, so a new name
installs the chart a second time.

### Charts in a git repository

Some projects publish their chart only in their git repository. `git-repos`
clones it into a directory with the name you give it, and `chart` is the path of
the chart inside it:

```yaml
code-server:
  chart: code-server/ci/helm-chart
  git-repos:
    code-server: https://github.com/coder/code-server
```

:::caution
The directory is deleted and cloned again on every deploy, a dry run included.
Never use the name of a directory which is already in your repository, and add the
name to `.gitignore`.
:::

## Add values and secrets

Install the helm-secrets plugins once on each machine. Every deploy with `vars` in
the settings needs them, and the command needs `charts.yaml` to exist:

```bash
rops charts update
```

With `vars` in the settings, `rops` passes Helm the files of the environment and
then the files of the chart. When two files set the same value, the last one wins:

1. `deploy/prod/values.yaml`
2. `deploy/prod/secrets.yaml`
3. `deploy/prod/web/values.yaml`
4. `deploy/prod/web/secrets.yaml`

The first two are shared by every chart and have to exist. The last two are
optional, and their directory is named after the entry in `charts.yaml`, not after its
`alias`.

The `secrets.yaml` files are encrypted with sops, so they can be committed. This
command opens one in your editor and encrypts it when you save, with the keys of
your [`.sops.yaml`](https://getsops.io/docs/usage/identities/config-file/):

```bash
sops deploy/prod/web/secrets.yaml
```

Some charts refuse values they do not define, and fail with the shared files. Set
`shared-vars: false` for them:

```yaml
cert-manager:
  chart: jetstack/cert-manager
  namespace: cert-manager
  shared-vars: false
  helm-repos:
    jetstack: https://charts.jetstack.io
```

## Deploy

See what a deploy would run:

```bash
rops charts deploy web --dry-run
```

It prints the two commands of the deploy, one to connect to the cluster and one to
install or upgrade the chart:

```
aws eks update-kubeconfig --name my-prod-cluster
DECRYPT_CHARTS=true helm secrets upgrade web-services ./charts/web --install --namespace services -f ...
```

A dry run does not check the chart or the values. It still adds the Helm
repositories and clones the git repositories of the chart.

Then deploy it:

```bash
rops charts deploy web
```

The environment is `prod` unless you give another one:

```bash
rops charts deploy web --env stage
```

:::note
The deploy leaves `kubectl` connected to the cluster of the environment.
:::

### Set the image to deploy

`--set` sets a value for one deploy, such as the tag of an image pushed with
[`rops docker push`](/commands/docker/#rops-docker-push). The name of the value,
`image.tag` here, depends on the chart:

```bash
rops charts deploy web --set image.tag=main-1234567 --wait
```

With `--wait` the command ends when the service is running, and fails if it does
not start.

### Pass other options to Helm

`--args` passes an option to Helm as it is. Write it with an equals sign,
otherwise `rops` reads the option as its own:

```bash
rops charts deploy web --args=--timeout=10m
```

## Give the service a public address

A block puts the service at an address of your domain, through
[Metablock](https://docs.metablock.io/blocks/). Add it to the chart:

```yaml
web:
  chart: ./charts/web
  description: The website
  block:
    name: www
    upstream: http://web.services.svc:8000
    routes:
      - name: main
        protocols: [https]
        paths: [/]
```

The `upstream` is the address of the service in the cluster,
`http://<service>.<namespace>.svc:<port>`. The block needs a `name` or a
`subdomain`, because it does not take the name of the chart.

The organization and the space of the block are in `rops.toml`:

```toml
[blocks]
org = "my-org"
default_space = "my-space"
```

`rops charts deploy web` now applies the block after the chart. Set an API key in
`METABLOCK_API_TOKEN` first, or run it in a
[GitHub Actions workflow](/github-actions/) which signs in by itself.

To change only the block, without running Helm:

```bash
rops charts deploy web --block
```

## Troubleshooting

**`Environment 'stage' not found in charts settings`**: `envs` in `rops.toml` does
not have the environment. If it does, look for an error above this one: a
`rops.toml` which cannot be parsed is replaced by the default settings.

**`Chart 'web' not found`**: `charts.yaml` has no entry with this name.
`rops charts list` shows the names.

**`No such file or directory`**: `charts.yaml` is not where `config` says, or
`helm` or `aws` is not installed. `rops settings` shows the location in use.

**`METABLOCK_API_TOKEN not set`**: the chart has a block and there is no API key.
The chart itself is already deployed. Set the key, and apply the block with
`--block`.

The [command reference](/commands/charts/) has every option, and the
[configuration](/configuration/#charts) every setting.
