---
title: Getting started
description: Install rops, configure it for your repository and run its first commands
---

This page takes you from nothing to a first deploy. If you are not sure what
`rops` does, read [what it is for](/) first.

## Install

```bash
curl -L https://raw.githubusercontent.com/quantmind/rops/main/dev/install-rops | bash
```

The script downloads the latest release for Linux on amd64 or arm64 and places
it in `$HOME/bin/rops`. Make sure this directory is in your `PATH`. To install
it somewhere else, set `ROPS_INSTALL_DIR` first:

```bash
export ROPS_INSTALL_DIR=/your/custom/path
```

Set `GITHUB_TOKEN` to avoid the rate limits of the GitHub API.

To update an installed `rops` to the latest release:

```bash
rops self-update
```

## Configure

`rops` reads a `rops.toml` file in the directory it runs from. Every section is
optional, so start with what you need:

```toml
[git]
default_branch = "main"

[docker]
image_repo_url = "ghcr.io/my-org"
files_path = "docker"

[charts]
envs = { prod = "my-eks-cluster" }
config = "charts/charts.yaml"
```

Check the settings in use, the defaults included:

```bash
rops settings
```

The [configuration reference](/configuration/) has every setting.

## Use

Build and push the image of `docker/web.dockerfile`:

```bash
rops docker build web
rops docker push web
```

See what the deploy of a chart would run, then deploy it:

```bash
rops charts deploy web --dry-run
rops charts deploy web
```

Apply a [Metablock](https://metablock.io) block, without a chart:

```bash
rops metablock block web.yaml --dry-run
rops metablock block web.yaml
```

The [command reference](/commands/) has every command and option. For what
blocks and applications are, see the
[Metablock documentation](https://docs.metablock.io) and its
[REST API](https://api.metablock.io/v1/docs).

To run these commands from a workflow, see [GitHub Actions](/github-actions/).

## Tools it runs

`rops` runs other command line tools, which have to be installed for the
commands using them:

| Command | Needs |
| --- | --- |
| `rops docker` | `docker` |
| `rops charts deploy` | `helm`, and `aws` to connect to the EKS cluster |
| `rops charts deploy` with `vars` | the helm-secrets plugins, installed by `rops charts update` |
| `rops metablock deploy --secrets` | `sops` |

`rops tools ls` lists the tools `rops` can install, `helm` and `kubectl`
among them, and `rops tools update <tool>` installs one.
