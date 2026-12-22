---
title: Configuration
description: The settings of rops.toml and the environment variables
---

`rops` reads its settings from `rops.toml`, in the directory it runs from. A
setting missing from the file takes the value of its environment variable, and
then its default.

Variables can also be in a `.env` file in the same directory. A variable already
in the environment wins over the file.

`rops settings` shows the settings in use.

:::caution
A `rops.toml` which cannot be parsed is reported as an error, and `rops` then
continues with the default settings.
:::

## `[git]`

| Setting | Variable | Default |
| --- | --- | --- |
| `default_branch` | `GIT_DEFAULT_BRANCH` | `main` |
| `branch` | | the branch checked out |
| `sha` | | the commit checked out |

## `[docker]`

| Setting | Variable | Default | |
| --- | --- | --- | --- |
| `files_path` | `DOCKER_FILES_PATH` | the current directory | Directory of the `<name>.dockerfile` files |
| `image_repo_url` | `DOCKER_IMAGE_REPO_URL` | | Registry the images are pushed to |
| `image_prefix` | `DOCKER_IMAGE_PREFIX` | | Prefix of the image names, `<prefix>-<name>` |
| `image_branch_tag_prefix` | `DOCKER_IMAGE_BRANCH_TAG_PREFIX` | `branch` | Prefix of the tags outside the default branch |
| `git_sha_arg` | `DOCKER_GIT_SHA_ARG` | | Build argument given the commit |

Images are tagged `<branch>-<sha>` on the default branch, and
`<image_branch_tag_prefix>-<sha>` on the others.

## `[charts]`

| Setting | Variable | Default | |
| --- | --- | --- | --- |
| `config` | `CHARTS_CONFIG` | `devops/charts/charts.yaml` | File defining the charts |
| `default_namespace` | `CHARTS_DEFAULT_NAMESPACE` | `services` | Namespace of the charts without one |
| `envs` | | | EKS cluster of each environment, by name |
| `vars` | | | Directory with the values and secrets of each environment |

`rops charts deploy` uses the `prod` environment unless `--env` is given, and it
has to be in `envs`.

With `vars`, the files below are passed to helm in this order. The ones of the
environment are required, unless the chart has `shared-vars: false`, and the
ones of the chart are optional:

1. `<vars>/<env>/values.yaml`
2. `<vars>/<env>/secrets.yaml`
3. `<vars>/<env>/<chart>/values.yaml`
4. `<vars>/<env>/<chart>/secrets.yaml`

## `[blocks]`

Settings of the [Metablock](https://metablock.io)
[REST API](https://api.metablock.io/v1/docs), for `rops metablock` and for the `block` of a
chart.

| Setting | Variable | Default | |
| --- | --- | --- | --- |
| `api_url` | `METABLOCK_API_URL` | `https://api.metablock.io` | |
| `default_space` | `METABLOCK_SPACE` | `metablock` | Space of the blocks without one |
| `org` | `METABLOCK_ORG` | `metablock` | Name or id of the organization owning the space |

Requests are authenticated with the API key in `METABLOCK_API_TOKEN`. Without
one, a GitHub Actions workflow with the `id-token: write` permission uses its
identity token, which has to belong to a Metablock app user. See
[GitHub Actions](/github-actions/) to set up either of them.

## `[project]`

| Setting | |
| --- | --- |
| `toml` | List of the TOML files `rops repo update-version` writes the version to |

## Other variables

| Variable | |
| --- | --- |
| `ROPS_CONFIG` | Path of the configuration file, `rops.toml` by default |
| `RUST_LOG` | Log level, `info` by default |
| `GITHUB_TOKEN` | Token for the GitHub API, to avoid its rate limits |

The options of the `rops metablock` commands have variables too, listed in the
[command reference](/commands/metablock/).
