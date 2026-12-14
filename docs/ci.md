# Continuous integration

CI runs only on tags; pushes to branches and pull requests run nothing, so
run the [checks](build-and-test.md#checks) your change touches before
pushing. Every tag runs two workflows, each checking one half of the
repository and pushing its [container image](deployment.md#container-images):

| Workflow | Checks | Pushes |
|---|---|---|
| `backend.yml` | format, clippy, the migrations, the offline query data, the Rust tests | the `app-server` image |
| `frontend.yml` | the generated protobuf code is current, `bun run check` in every package | the `dashboard` image |

Both fail unless the tag points at a commit on `main`.

Started by hand only:

- the `Conformance` workflow, the
  [OpenID conformance](build-and-test.md#openid-conformance) run;
- the [browser test](build-and-test.md#browser-test) has no workflow: run it
  locally.
