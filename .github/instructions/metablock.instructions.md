# Metablock Instructions

`rops metablock` and the `block` of a chart call the REST API of
[metablock](https://metablock.io). The code is in `src/metablock.rs`.

Start from <https://docs.metablock.io/llms.txt>. It is the index of the
documentation for AI agents, and links to the abridged and complete
documentation and to the OpenAPI specification.

- Read the documentation for what spaces, blocks, servers and applications are
  and how they behave, and the OpenAPI specification for the exact endpoints
  and fields. Fetch them before adding or changing an API call, and never guess
  an endpoint or a field.
- Check what `src/metablock.rs` and the `Metablock` section of `readme.md`
  already cover before adding a command.
