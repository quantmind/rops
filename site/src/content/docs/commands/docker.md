---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops docker"
description: "Build and push Docker images"
editUrl: false
sidebar:
  label: "rops docker"
  order: 2
---

Build and push Docker images

The images of a repository are built from `<name>.dockerfile` files kept in one directory, and pushed to one registry. The tag comes from git, so an image can always be traced to the commit it was built from: `<branch>-<sha>` on the default branch, and `branch-<sha>` on any other.

An image for both amd64 and arm64 takes three steps: `build` and `push --arch` on a machine of each architecture, then `manifest` once to join the two under one tag.

The registry, the directory and the prefixes are in the `[docker]` section of `rops.toml`.

## `rops docker build`

Build a Docker image

It builds `<name>.dockerfile` from the `files_path` directory, with the current directory as the build context. The image is named after it, with the `image_prefix` of the settings. With `git_sha_arg` in the settings, the commit is passed as that build argument.

```bash
rops docker build [OPTIONS] <NAME>
```

| Argument | Description |
| --- | --- |
| `<NAME>` | Image name |
| `-d, --dockerfile <DOCKERFILE>` | Path to the Dockerfile |
| `--tag-url` | Also tag the image with the url of the registry |
| `-b, --build-args <BUILD_ARGS>` | Build arguments, as key=value |

## `rops docker push`

Push a Docker image to the registry

It tags the image already built with `rops docker build` with the branch and the commit, and pushes it to the `image_repo_url` of the settings.

```bash
rops docker push [OPTIONS] <NAME>
```

| Argument | Description |
| --- | --- |
| `<NAME>` | Image name |
| `--arch` | Add architecture suffix to image tag (e.g. -amd64, -arm64) |

## `rops docker manifest`

Join the amd64 and arm64 images under one tag

It creates and pushes a manifest, so the same tag runs on both architectures. The two images have to be in the registry already, pushed with `rops docker push --arch`. On the default branch it updates the `latest` tag too.

```bash
rops docker manifest <NAME>
```

| Argument | Description |
| --- | --- |
| `<NAME>` | Image name |
