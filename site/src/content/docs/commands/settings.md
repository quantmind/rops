---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops settings"
description: "Show the settings in use"
editUrl: false
sidebar:
  label: "rops settings"
  order: 1
---

Show the settings in use

The settings are read from `rops.toml` and from environment variables, and the ones set in neither have a default. This shows the result, so it is the first thing to run when a command does not do what you expect. The GitHub token is masked.

```bash
rops settings [OPTIONS]
```

| Argument | Description |
| --- | --- |
| `--raw` | Output raw JSON instead of a table |
