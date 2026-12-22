---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops charts"
description: "Deploy Helm charts to Kubernetes"
editUrl: false
sidebar:
  label: "rops charts"
  order: 3
---

Deploy Helm charts to Kubernetes

The charts of a repository are listed in one yaml file, each with its Helm chart, its repository and its namespace. Deploying one by its name then takes a single command, the same on your machine and in a pipeline, with no Helm options to remember.

`rops` connects to the EKS cluster of the environment, collects the values and the encrypted secrets of the environment and of the chart, and runs `helm upgrade --install`. A chart can also have a [Metablock](https://metablock.io) block, which puts the deployed service on a public domain.

The clusters and the location of the files are in the `[charts]` section of `rops.toml`.

## `rops charts list`

List the charts which can be deployed

These are the charts of the file set by `config` in the `[charts]` section of `rops.toml`, with the Helm chart and the namespace of each, and whether it has a Metablock block.

Alias: `ls`

```bash
rops charts list [OPTIONS]
```

| Argument | Description |
| --- | --- |
| `--raw` | Output raw JSON instead of a table |

## `rops charts update`

Install or update the helm-secrets plugins

Helm needs them to read encrypted `secrets.yaml` files. They are downloaded from the helm-secrets releases, and their signature is verified. Run this once on a new machine, and again to update them.

```bash
rops charts update
```

## `rops charts deploy`

Deploy a chart, or upgrade it when it is already deployed

It adds the Helm repositories of the chart, connects to the EKS cluster of the environment with the `aws` command, and runs `helm upgrade --install` with the values and the secrets of the environment and of the chart. It then creates or updates the block of the chart on Metablock, if it has one.

Use `--dry-run` to see the commands and the block without deploying, and `--block` to apply only the block.

```bash
rops charts deploy [OPTIONS] <CHART>
```

| Argument | Description |
| --- | --- |
| `<CHART>` | The name of the chart |
| `-e, --env <ENV>` | Environment to deploy to, one of `envs` in the settings, `prod` when not given |
| `-n, --namespace <NAMESPACE>` | Namespace to deploy to, instead of the one of the chart or the settings |
| `-v, --vars <VARS>` | Directory of the values and secrets, instead of `vars` in the settings |
| `-a, --args <ARGS>` | Arguments passed to helm as they are |
| `-s, --set <SET>` | Helm values to set, as key=value |
| `-b, --block` | Apply only the block of the chart, without running helm |
| `--wait` | Wait for deployment to finish |
| `--dry-run` | Show what would be deployed without deploying it |
