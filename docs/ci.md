# Continuous integration

CI runs only on tags; pushes to branches and pull requests run nothing, so
run the [checks](build-and-test.md#checks) your change touches before
pushing. Every tag runs two workflows, each checking one half of the
repository:

| Workflow | Checks |
|---|---|
| `backend.yml` | format, clippy, the migrations, the offline query data, the Rust tests (against PostgreSQL, Redis, Iggy and Meilisearch) |
| `frontend.yml` | the generated protobuf code is current, `bun run check` in every package |

Both fail unless the tag points at a commit on `main`. Neither publishes
anything: a deployment builds from source, with the [Nix flake](deployment.md#nix)
or the [container images](deployment.md#container-images).

Started by hand only:

- the `Conformance` workflow, the
  [OpenID conformance](build-and-test.md#openid-conformance) run;
- the [browser test](build-and-test.md#browser-test) has no workflow: run it
  locally.
