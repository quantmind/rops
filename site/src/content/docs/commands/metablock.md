---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops metablock"
description: "Publish websites and run services on Metablock"
editUrl: false
sidebar:
  label: "rops metablock"
  order: 4
---

Publish websites and run services on [Metablock](https://metablock.io)

[Metablock](https://metablock.io) is a cloud platform that serves your websites and runs your services. These commands manage three of its parts from files kept in your repository. A block is one website or service at an address of your domain. An application is a service run from a container image on a Metablock server. An html bundle is the files of a website, deployed to an html block.

They use the [REST API](https://api.metablock.io/v1/docs) with the API key in `METABLOCK_API_TOKEN`. A GitHub Actions workflow with the `id-token: write` permission needs no key, it signs in with its own identity.

The space and the organization are in the `[blocks]` section of `rops.toml`. The [documentation](https://docs.metablock.io) explains what spaces, blocks, servers and applications are.

## `rops metablock block`

Create or update a block from its yaml manifest

A block is one website or service served at an address of your domain. An html block, with `html: true`, serves the files of a website. Any other block forwards the requests of its routes to an upstream, a service you run.

The block is named after the manifest file, unless the manifest has a name or a subdomain. It is created when the space does not have it, and updated when it does. In the manifest, `{{ space }}` and `{{ block }}` are replaced with the space and the name of the file.

```bash
rops metablock block [OPTIONS] <PATH>
```

| Argument | Description |
| --- | --- |
| `<PATH>` | Path of the yaml manifest, or of a directory of them, a template given space and block |
| `--space <SPACE>` | Space of the block, instead of the one of the manifest or settings |
| `--dry-run` | Show the request without calling the API |

## `rops metablock deploy`

Deploy a tag of an application to a server, from its yaml manifest

The manifest says what the application needs: its image, cpu, memory, port and environment variables. The application is named after the file, so `web.yaml` is the application `web`. In the manifest, `{{ server }}`, `{{ app }}` and `{{ tag }}` are replaced with the server, the name of the application and the tag.

The application is created when the server does not have it. Otherwise only the fields which changed are updated, and the tag is deployed when it is not the one running, so running it twice changes nothing.

```bash
rops metablock deploy [OPTIONS] <PATH> --server <SERVER> --tag <TAG>
```

| Argument | Description |
| --- | --- |
| `<PATH>` | Path of the yaml manifest, a template given server, app and tag |
| `--server <SERVER>` | Server id or name. Variable: `METABLOCK_SERVER` |
| `--tag <TAG>` | Image tag to deploy. Variable: `METABLOCK_TAG` |
| `--name <NAME>` | Deployment name. Default: `shipped from rops`. Variable: `METABLOCK_NAME` |
| `--secrets <SECRETS>` | File with the secrets of the application, encrypted with sops |
| `--dry-run` | Show the manifest without deploying it |

## `rops metablock ship`

Deploy the files of a website to an html block

It zips the directory with the built website and uploads it as a new deployment of the block. The html block has to exist already, create it with `rops metablock block`.

Ship to `stage` to try a deployment, and to `prod` to make it live.

```bash
rops metablock ship [OPTIONS] <PATH> --block-id <BLOCK_ID>
```

| Argument | Description |
| --- | --- |
| `<PATH>` | Path of the directory with the html bundle |
| `--block-id <BLOCK_ID>` | Id of the html block. Variable: `METABLOCK_BLOCK_ID` |
| `--env <ENV>` | Environment to ship to. One of `prod`, `stage`. Default: `prod`. Variable: `METABLOCK_ENV` |
| `--name <NAME>` | Deployment name. Default: `shipped from rops`. Variable: `METABLOCK_NAME` |
| `--timeout <TIMEOUT>` | Timeout of the upload in seconds. Default: `60`. Variable: `METABLOCK_API_TIMEOUT` |
| `--dry-run` | List the files of the bundle without shipping it |
