---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops tools"
description: "Install and update the command line tools used in operations"
editUrl: false
sidebar:
  label: "rops tools"
  order: 7
---

Install and update the command line tools used in operations

`rops` runs tools such as `helm`, `kubectl` and `sops`. These commands download them from their official releases into `$HOME/bin`, so a new machine or a pipeline can be set up without a package manager.

## `rops tools list`

List the tools which can be installed

Alias: `ls`

```bash
rops tools list [OPTIONS]
```

| Argument | Description |
| --- | --- |
| `--raw` | Output raw JSON instead of a table |

## `rops tools update`

Install a tool, or update it to another version

It downloads the release for the system and the architecture of the machine to `$HOME/bin`, which has to be in your `PATH`.

```bash
rops tools update [OPTIONS] <TOOL>
```

| Argument | Description |
| --- | --- |
| `<TOOL>` | Name of the tool, from `rops tools list` |
| `-v, --version <VERSION>` | Version to install, the latest when not given |
