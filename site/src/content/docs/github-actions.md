---
title: GitHub Actions
description: Install rops in a workflow and sign in to Metablock with federation or an API key
---

A workflow can run every `rops` command. The commands which call the
[Metablock](https://metablock.io) API, `rops metablock` and `rops charts deploy`
for a chart with a `block`, have to sign in first, in one of two ways:

| | Federation | API key |
| --- | --- | --- |
| Credential | the identity token GitHub issues to the job | a key stored as a GitHub secret |
| Acts as | an app of your organization | the user who created the key |
| Lifetime | one hour | until it is deleted, or its `ttl` elapses |
| Set up | an app with the identity of the repository | a secret in the repository |

Use federation when you can: there is no secret to store, leak or replace.

## Install rops

The `setup-rops` action installs the latest release on a Linux runner, amd64 or
arm64, and adds it to the `PATH`:

```yaml
- uses: quantmind/rops/.github/actions/setup-rops@main
  env:
    GITHUB_TOKEN: ${{ github.token }}
```

The `GITHUB_TOKEN` avoids the rate limits of the GitHub API. It does not sign in
to Metablock.

## Federation

GitHub issues an identity token to the job, and `rops` exchanges it for a session
of a Metablock app. An app is a member of your organization which cannot log in,
and only authenticates with the identities you add to it.

### 1. Find the subject of the workflow

The identity is the subject of the token, and it has to match exactly, without
wildcards. It depends on how the job runs:

| Job | Subject |
| --- | --- |
| with an `environment` | `repo:my-org/my-repo:environment:prod` |
| on a branch | `repo:my-org/my-repo:ref:refs/heads/main` |
| on a tag | `repo:my-org/my-repo:ref:refs/tags/v1.2.0` |

A job with an `environment` has the first subject, whatever its branch or tag. It
suits releases, because the subject of a tag changes with every tag. Limit the
branches and tags which can use the environment in its settings on GitHub,
otherwise a workflow on any branch can deploy with it.

:::caution
Repositories created, renamed or transferred after July 15, 2026 have the ids of
the owner and of the repository in the subject, as in
`repo:my-org@123456/my-repo@456789:environment:prod`. See
[immutable subject claims](https://docs.github.com/en/actions/reference/security/oidc#immutable-subject-claims).
:::

To see the subject of a job, add this step to it. The job needs the
`id-token: write` permission:

```yaml
- name: Show the subject of the identity token
  run: |
    curl -sS --fail -H "Authorization: Bearer $ACTIONS_ID_TOKEN_REQUEST_TOKEN" \
      "$ACTIONS_ID_TOKEN_REQUEST_URL&audience=api.metablock.io" |
      jq -r '.value | split(".")[1] | gsub("-"; "+") | gsub("_"; "/") | @base64d | fromjson | .sub'
```

### 2. Create the app

An administrator of the organization does this once, from their own machine, with
their API key in `METABLOCK_API_TOKEN`. Create the app:

```bash
curl -sS https://api.metablock.io/v1/orgs/my-org/apps \
  -H "x-metablock-api-key: $METABLOCK_API_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"name": "my-repo-deploy", "role": "member"}'
```

The `role` is a role of the organization, `member` by default. Then add the
subject to the app, with the `app_id` of the response:

```bash
curl -sS https://api.metablock.io/v1/orgs/my-org/apps/<app_id>/identities \
  -H "x-metablock-api-key: $METABLOCK_API_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"provider": "github", "subject": "repo:my-org/my-repo:environment:prod"}'
```

An app can have many identities, for example one for each environment. An identity
belongs to one app only.

### 3. Write the workflow

Give the job the `id-token: write` permission, and do not set
`METABLOCK_API_TOKEN`:

```yaml
name: deploy

on:
  push:
    branches: [main]

jobs:
  deploy:
    runs-on: ubuntu-latest
    environment: prod
    permissions:
      contents: read
      id-token: write
    env:
      METABLOCK_ORG: my-org
    steps:
      - uses: actions/checkout@v4
      - uses: quantmind/rops/.github/actions/setup-rops@main
        env:
          GITHUB_TOKEN: ${{ github.token }}
      - name: Apply the block
        run: rops metablock block web.yaml --space my-space
```

`contents: read` is there because a job with `permissions` loses the ones it does
not list, and the checkout of a private repository needs it.

`METABLOCK_ORG` is not needed when `rops.toml` has the `org` in its
[`[blocks]` section](/configuration/#blocks).

## API key

Use an API key when the job cannot have an identity token. The key has the
permissions of the user who created it.

Create a key for the workflow with the API, from your own machine and with a key
you already have. The `ttl` is in seconds, 90 days here, and a key without one
never expires:

```bash
curl -sS https://api.metablock.io/v1/user/tokens \
  -H "x-metablock-api-key: $METABLOCK_API_TOKEN" \
  -H "Content-Type: application/json" \
  -d '{"tags": ["github-actions", "my-repo"], "ttl": 7776000}'
```

The response is the only place with the full `key`. Store it as a secret of the
repository, the command asks for the value:

```bash
gh secret set METABLOCK_API_TOKEN --repo my-org/my-repo
```

Then pass the secret to the steps which need it:

```yaml
jobs:
  deploy:
    runs-on: ubuntu-latest
    permissions:
      contents: read
    env:
      METABLOCK_ORG: my-org
    steps:
      - uses: actions/checkout@v4
      - uses: quantmind/rops/.github/actions/setup-rops@main
        env:
          GITHUB_TOKEN: ${{ github.token }}
      - name: Apply the block
        run: rops metablock block web.yaml --space my-space
        env:
          METABLOCK_API_TOKEN: ${{ secrets.METABLOCK_API_TOKEN }}
```

## Other deployments

Both ways to sign in work with the other commands. Deploy an application with the
commit as its tag:

```yaml
- run: rops metablock deploy web.yaml --server my-server --tag ${{ github.sha }}
```

Ship a website to an html block:

```yaml
- run: rops metablock ship ./dist --block-id <block-id> --env prod
```

The [command reference](/commands/metablock/) has every option.

## Troubleshooting

**`METABLOCK_API_TOKEN not set and not in a GitHub Actions workflow allowed to
request a token`**: the job has neither a key nor the `id-token: write`
permission. Workflows run by a pull request from a fork usually get neither, so
use `--dry-run` there, which calls no API.

**`401` when exchanging the identity token**: no active app has the subject of the
job as an identity. Compare it with the output of the
[step showing the subject](#1-find-the-subject-of-the-workflow).

**`401` with federation set up, and no exchange in the logs**:
`METABLOCK_API_TOKEN` is set, and it comes before federation. It counts as set
when it is empty, which is what a secret that does not exist gives. Remove it from
the `env` of the workflow.

**The organization is refused or not found**: set `METABLOCK_ORG`, or the `org` of
`rops.toml`, to the organization the app or the user is a member of. It is
`metablock` by default.
