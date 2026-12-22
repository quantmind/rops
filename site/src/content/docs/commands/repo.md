---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops repo"
description: "Show the git state of the repository and release a new version"
editUrl: false
sidebar:
  label: "rops repo"
  order: 5
---

Show the git state of the repository and release a new version

`info` shows what `rops` takes from git, which decides the tags of the Docker images. `update-version` sets the version of the project, commits it and pushes its tag.

## `rops repo info`

Show the branch, the commit and an example of an image url

```bash
rops repo info
```

## `rops repo update-version`

Set the version of the project, then commit, tag and push it

It writes the version to the files listed as `toml` in the `[project]` section of `rops.toml`, commits every change to the tracked files, creates the `v<version>` tag and pushes the tags. The branch itself is not pushed. Run it with no other changes in the repository, as they would be part of the commit.

```bash
rops repo update-version <VERSION>
```

| Argument | Description |
| --- | --- |
| `<VERSION>` | The new version, such as 1.2.0 |
