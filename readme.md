# rOps

Rust operations tool for managing Docker images and Helm charts deployment.

## Installation

`Rops` can self-update, but you can also install it manually by running the following command:

```bash
curl -L https://raw.githubusercontent.com/quantmind/rops/main/dev/install-rops | bash
```

It will download the latest release from GitHub and place the executable in `$HOME/bin/rops`. Make sure that this directory is in your `PATH` to use `rops` from anywhere. if you want to specify a different installation directory, you can set the `ROPS_INSTALL_DIR` environment variable before running the installer:

```bash
export ROPS_INSTALL_DIR=/your/custom/path
```

If `GITHUB_TOKEN` is set in your environment, github installers will use it to authenticate with the GitHub API and avoid rate limits. You can set it with:

```bash
export GITHUB_TOKEN=your_token
```

## Configuration

`rops` reads your local `.env` file if it exists, so that you can configure these environment variables:

* `ROPS_CONFIG`: path to the `rops.toml` configuration file (default: `rops.toml`)
* `RUST_LOG`: set the log level (default: `info`)
* `GITHUB_TOKEN`: GitHub token for authenticated API requests (optional)

To get started, create a `rops.toml` file in the root of your project. Every section is optional. This repository has [its own](rops.toml), which you can use as an example:

```toml
[git]
default_branch = "main"

[project]
toml = ["Cargo.toml"]
```

## Metablock

`rops metablock` deploys to [metablock](https://metablock.io). It authenticates
with the API key in `METABLOCK_API_TOKEN`, or, in a GitHub Actions workflow with
the `id-token: write` permission, with the identity token of the workflow. The
organization is the `org` of the `[blocks]` section of `rops.toml`, or
`METABLOCK_ORG`.

### Deploy an application

```bash
rops metablock deploy web.yaml --server my-server --tag 1.2.0
```

The manifest is a YAML file with the fields of the application, which is named
after the file, so `web.yaml` is the application `web`:

```yaml
image: ghcr.io/my-org/web
cpu: 0.5
memory: 512
port: 8080
env:
  RELEASE: "{{ tag }}"
```

`{{ server }}`, `{{ app }}` and `{{ tag }}` are replaced with the server, the
name of the application and the tag. The application is created when the server
does not have it. Otherwise the fields which differ from the manifest are
updated, and the tag is deployed when it is not the one running.

* `--secrets web.secrets.yaml`: file encrypted with
  [sops](https://github.com/getsops/sops), with the secrets by name under a
  `secrets` key. They are sent when the file changed since the last deployment,
  and a secret no longer in the file is removed from the application.
  The `secrets` key is required, and `secrets: {}` removes them all.
* `--dry-run`: show the manifest and deploy nothing.

### Ship an html bundle

```bash
rops metablock ship ./dist --block-id <block-id> --env stage
```

It zips the directory and deploys it to the html block. `--env` is `prod` (the
default) or `stage`, and `--dry-run` lists the files and ships nothing.

The options can also be set with the `METABLOCK_SERVER`, `METABLOCK_TAG`,
`METABLOCK_BLOCK_ID`, `METABLOCK_ENV`, `METABLOCK_NAME` and
`METABLOCK_API_TIMEOUT` environment variables.
