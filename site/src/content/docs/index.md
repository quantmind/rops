---
title: rOps
description: What rops is, what it does and when to use it
---

`rops` is a command line tool that takes the code in your repository to
production. It builds your Docker images, deploys your services to Kubernetes
with Helm, and publishes websites and services on
[Metablock](https://metablock.io).

It is a single executable for Linux, open source and written in Rust.

**Useful links:** [Metablock](https://metablock.io) ·
[Metablock documentation](https://docs.metablock.io) ·
[Metablock REST API](https://api.metablock.io/v1/docs) ·
[Source on GitHub](https://github.com/quantmind/rops)

## The problem it solves

Shipping a service takes many tools: `docker` to build it, `aws` to connect to
the cluster, `helm` to deploy it, `sops` to read its secrets, and an API to put
it on a domain. Each has its own options, which end up copied between scripts,
pipelines and people's notes.

With `rops` those details are written once, in files kept next to the code. A
deploy is then one short command:

```bash
rops charts deploy web
```

The command is the same on your machine and in a pipeline, and `--dry-run`
shows what a deploy would do before it does it.

## What you can do with it

| To | Use |
| --- | --- |
| Build images for amd64 and arm64, tagged with the git commit | [`rops docker`](/commands/docker/) |
| Deploy services to Kubernetes, with encrypted secrets | [`rops charts`](/commands/charts/) |
| Publish a website or a service on your domain | [`rops metablock`](/commands/metablock/) |
| Run a container without a Kubernetes cluster | [`rops metablock deploy`](/commands/metablock/#rops-metablock-deploy) |
| Install `helm`, `kubectl`, `sops` and other tools | [`rops tools`](/commands/tools/) |
| Release a new version of a project | [`rops repo`](/commands/repo/) |

Each part works without the others. You can use `rops` only to publish a
website, or only to build images.

## How it works

`rops` reads a `rops.toml` file from your repository, which says where things
are: the image registry, the clusters, the charts and the Metablock space. It
then runs the tools you already know, and prints the `docker`, `aws` and `helm`
commands as it runs them, so you can see what a deploy does.

A service usually goes through three steps:

1. **Build.** `rops docker build web` and `rops docker push web` build the image
   and push it to your registry.
2. **Deploy.** `rops charts deploy web` installs or upgrades the service in the
   cluster.
3. **Publish.** If the chart has a block, the same command makes the service
   reachable on your domain, through Metablock.

## What is Metablock?

[Metablock](https://metablock.io) is a cloud platform that puts websites and
services on the internet and runs them for you. You bring a domain, and the
files of a website or the container image of a service, and Metablock serves
them over HTTPS. `rops` works with these parts of it:

- A **space** is the home of one of your domains, such as `example.com`.
- A **block** is one website or service at an address of the space, such as
  `www.example.com`.
- An **application** is a service that Metablock runs from a container image, on
  a **server** of your organization.

The [Metablock documentation](https://docs.metablock.io) explains each of them.
Everything `rops metablock` does goes through the
[Metablock REST API](https://api.metablock.io/v1/docs), which you can also use
directly.

You need a Metablock account only for `rops metablock`, and for charts with a
block.

## AI agents

This documentation is also published as plain text for AI agents and LLMs,
following the [llms.txt](https://llmstxt.org) convention:

- [llms.txt](/llms.txt): the index, start here
- [llms-full.txt](/llms-full.txt): the complete documentation in one file
- [llms-small.txt](/llms-small.txt): a compact version, for a shorter context

## Next

[Install rops](/getting-started/) and run your first commands, or look at
everything it can do in the [command reference](/commands/).
