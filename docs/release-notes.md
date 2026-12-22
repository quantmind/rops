# Release notes

## v0.8.1

A fix release: the routes of a block keep their HTTP methods. The documentation
site also explains how to use `rops` in GitHub Actions.

### Improvements and fixes

- The `methods` of a route of a block are sent to the metablock API. They were
  ignored, so a route with `methods: [post]` accepted every method
  ([#15](https://github.com/quantmind/rops/pull/15)).

### Documentation and assets

- A [GitHub Actions](https://rops.metablock.io/github-actions/) page explains
  how to install `rops` in a workflow and sign in to Metablock, with the
  identity token of the workflow or with an API key.

[Full changelog](https://github.com/quantmind/rops/compare/v0.8.0...v0.8.1)

## v0.8.0

Blocks, applications and html sites can be deployed to
[Metablock](https://metablock.io) from the command line, without a chart, and
GitHub Actions workflows can do it without an API key. `rops` also has a
documentation site, at [rops.metablock.io](https://rops.metablock.io).

### New features

- `rops metablock block` creates or updates a block from its yaml manifest, or
  every block of a directory of manifests
  ([#13](https://github.com/quantmind/rops/pull/13)).
- `rops metablock deploy` deploys a tag of an application to a server from its
  yaml manifest. It creates the application when the server does not have it,
  and otherwise updates only what changed. The secrets of the application can be
  in a file encrypted with sops
  ([#13](https://github.com/quantmind/rops/pull/13)).
- `rops metablock ship` deploys a directory with the files of a website to an
  html block, in the `prod` or `stage` environment
  ([#13](https://github.com/quantmind/rops/pull/13)).
- Without a `METABLOCK_API_TOKEN`, a GitHub Actions workflow with the
  `id-token: write` permission signs in to the metablock API with its identity
  token, which has to belong to a metablock app user. This applies to the
  `block` of a chart too
  ([#11](https://github.com/quantmind/rops/pull/11)).

### Improvements and fixes

- The `access` and `acme` fields of the `block` of a chart are sent to the
  metablock API. They were ignored, so a block with `access: authenticated` was
  created as public
  ([#13](https://github.com/quantmind/rops/pull/13)).
- The `routes` of a block are optional, because an html block needs none
  ([#13](https://github.com/quantmind/rops/pull/13)).
- The help of every command explains what it is for and what it does
  ([#14](https://github.com/quantmind/rops/pull/14)).

### Documentation and assets

- The documentation site has an introduction, the configuration reference and a
  page for each command, generated from the command definitions
  ([#14](https://github.com/quantmind/rops/pull/14)).

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.7...v0.8.0)

## v0.7.7

A fix release: a chart deploys without a `secrets.yaml` of its own, and every
section of `rops.toml` is optional.

### Improvements and fixes

- The `values.yaml` and `secrets.yaml` in the directory of a chart are passed
  to helm only if they exist. A chart with one and not the other failed to
  deploy. A missing file is logged. The files shared by every chart of the
  environment are still required, unless the chart sets `shared-vars: false`.
- The `git`, `docker` and `project` sections of `rops.toml` are optional. A
  file without one of them failed to parse, and `rops` carried on with the
  default settings, ignoring the rest of the file.
- Without a `rops.toml`, the git branch, the git SHA and the `DOCKER_*`
  environment variables are read as they are with an empty one. They were left
  blank.

### Documentation and assets

- The repository has its own `rops.toml`, which the readme uses as the example.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.6...v0.7.7)

## v0.7.6

A fix release: blocks are applied again by the metablock API, which now
stores the upstream on each route.

### Improvements and fixes

- Each route of a block accepts an `upstream`, the URL of the service
  receiving its requests. The `upstream` of the block is now optional and is
  copied to every route without one, so existing charts configurations work
  unchanged. It is no longer sent as a field of the block. A route left with
  no upstream fails before calling the API, naming the route.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.5...v0.7.6)

## v0.7.5

A fix release: a dry run of the charts command no longer touches metablock
blocks.

### Improvements and fixes

- A dry run of a chart with a `block` no longer creates or updates the block
  through the metablock API. It logs the block name, its space and the request
  body that a deploy would send. It needs no API token, so it also works where
  no metablock credentials are configured. It cannot tell whether the block
  would be created or updated, because that needs the API.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.4...v0.7.5)

## v0.7.4

Metablock blocks can be served at a subdomain, and two fields of the block
configuration that never reached the metablock API now do.

### New features

- A block in the charts configuration accepts a `subdomain`, two slugs joined
  by a dot such as `pgadmin.sso`, serving the block at
  `pgadmin.sso.<space domain>`. The `name` can then be left out: the block is
  named after the subdomain with the dot replaced by a dash, `pgadmin-sso`,
  as the metablock API names it. A block needs one of the two, and blocks with
  a `name` are applied exactly as before.

### Improvements and fixes

- The CDN setting of a block is sent as `use_cdn`, the field the metablock API
  reads. It was sent as `used_cdn`, which the API ignored, so a block was
  always created without the CDN. A chart configuration sets it with
  `use_cdn: true`.
- A block without `tags` no longer fails to apply with a 422: the tags are
  left out of the request rather than sent as `null`, which the metablock API
  refuses.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.3...v0.7.4)

## v0.7.3

A small release for charts whose values schema rejects keys it does not
define.

### New features

- A chart in the charts configuration accepts `shared-vars: false`, which
  deploys it without the `values.yaml` and `secrets.yaml` shared by every
  chart of the environment, passing only the chart's own. Needed for charts
  such as the community Loki chart, which fails on the top-level `vars` and
  `secrets` keys of the shared files. Charts without the setting are deployed
  exactly as before.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.2...v0.7.3)

## v0.7.2

A small release that lets metablock routes carry tags.

### New features

- Routes in a metablock configuration accept an optional `tags` list, sent
  to the metablock API with the block so that extensions can find the route
  by tag. Routes without tags are sent exactly as before.

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.1...v0.7.2)

## v0.7.1

A bug-fix release for chart deploys, multi-arch Docker images and GitHub
release downloads.

### Improvements and fixes

- Deploying a chart no longer fails with "no cached repo found" when its Helm
  repository is already registered with a missing or stale index: rops now
  adds the repository with `--force-update`, which always downloads its index
  ([#9](https://github.com/quantmind/rops/pull/9)).
- Multi-arch Docker builds disable BuildKit's default attestations, so each
  pushed per-arch image is a plain image that `docker manifest create`
  accepts ([#9](https://github.com/quantmind/rops/pull/9)).
- A failed GitHub API request when downloading a tool release now reports the
  HTTP status and the API's message instead of an opaque "error decoding
  response body" ([#8](https://github.com/quantmind/rops/pull/8)).

[Full changelog](https://github.com/quantmind/rops/compare/v0.7.0...v0.7.1)

## v0.7.0

Kubernetes tooling and Helm 4 support. `kubectl` can now be installed as a
managed tool, and `rops charts update` installs the signed helm-secrets
plugins that Helm 4 requires.

### New features

- `kubectl` is available as a third-party tool, downloaded from the official
  `dl.k8s.io` release site at the latest Kubernetes version
  ([#5](https://github.com/quantmind/rops/pull/5)).
- `rops charts update` installs the latest `secrets`, `secrets-getter` and
  `secrets-post-renderer` plugins from the helm-secrets GitHub release,
  verifying their signatures with the helm-secrets author's public key, which
  is built into rops. Helm 4 only installs signed plugins
  ([#6](https://github.com/quantmind/rops/pull/6)).

[Full changelog](https://github.com/quantmind/rops/compare/v0.6.0...v0.7.0)

## v0.6.0

Readable listings and a sturdier installer.

- `rops charts ls`, `rops tools ls` and `rops settings` print a table, with a
  `--raw` flag for JSON output ([#4](https://github.com/quantmind/rops/pull/4)).
- The `install-rops` script retries transient GitHub API errors and reports
  why a request failed ([#3](https://github.com/quantmind/rops/pull/3)).

[Full changelog](https://github.com/quantmind/rops/compare/v0.5.6...v0.6.0)

## v0.5.6

A fix for the metablock block API. Deploying a chart with a `block` section
failed with `error decoding response body`, because the API now resolves the
organization a request acts within from a header rops did not send.

### Improvements and fixes

- Send the `x-metablock-org-id` header on every block request. The organization
  is taken from the `[blocks] org` setting or the `METABLOCK_ORG` variable and
  resolved to its id, since the header matches organizations by id only. It
  defaults to `metablock`, the organization owning the spaces, which is not
  named after them: the `quantmind` space belongs to the `metablock`
  organization ([#2](https://github.com/quantmind/rops/pull/2)).
- Report an error response from the metablock API by its status and body.
  `get_block` decoded the response without looking at the status, turning the
  `422` answered to a request missing the header into reqwest's opaque
  `error decoding response body`; `create_block` and `update_block` reported
  client errors but not server ones
  ([#2](https://github.com/quantmind/rops/pull/2)).

### Documentation and assets

- Release bodies are now published from this file, see the release
  instructions in `.github/instructions/release.instructions.md`.

[Full changelog](https://github.com/quantmind/rops/compare/v0.5.5...v0.5.6)
