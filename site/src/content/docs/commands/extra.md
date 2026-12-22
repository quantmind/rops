---
# generated from the command definitions by `make docs-reference`, do not edit
title: "rops extra"
description: "Small utilities which fit nowhere else"
editUrl: false
sidebar:
  label: "rops extra"
  order: 8
---

Small utilities which fit nowhere else

## `rops extra cookie-secret`

Generate a strong cookie secret for OAuth2

A random value to set as the cookie secret of a service such as OAuth2 Proxy, which encrypts its session cookies with it.

```bash
rops extra cookie-secret [OPTIONS]
```

| Argument | Description |
| --- | --- |
| `-l, --length <LENGTH>` | Number of random bytes in the secret. Default: `32` |
