# `mcp`

A [Model Context Protocol](https://modelcontextprotocol.io) server: an MCP
client (an AI assistant) signs its user in through Veritas and then calls
what the modules offer AI, as that member.
[`docs/mcp.md`](../../docs/mcp.md) says how to connect a client.

It is a transport and holds no tool: a module's operations live in its own
`ai` directory as [`ai_toolset`](../../lib/ai_toolset) toolsets, and
`app-server` hands them all to `McpHttp`. It depends on `base`, on
`connection` (the tokens it admits) and on `ai_toolset`, and nothing
depends on it. It has no table, event, permission or gRPC service of its
own: `app-server`'s `mcp` worker serves its two HTTP endpoints.

## Authorization

The endpoint is an OAuth 2.0 protected resource whose authorization server is
`connection`'s OIDC provider:

- It publishes its protected resource metadata (RFC 9728), naming the
  provider's issuer. An MCP client finds the provider's endpoints from the
  issuer's OIDC discovery document.
- A request without an access token, or with one it does not accept, gets
  `401` and a `WWW-Authenticate: Bearer` challenge naming the metadata.
- An access token is accepted while it is unexpired, the session it was
  issued under is live, its member is active and the application's access
  rule still admits the member (`connection`'s `AuthenticateAccessToken`),
  **and** the application it was issued to is listed in `@mcp/server`.

The provider does not bind a token to a resource (it ignores RFC 8707's
`resource` parameter), so every token it issues would otherwise open the
endpoint. The list of applications is the audience check: only an
application an administrator registered for an MCP client gets in. Clients
are not registered dynamically.

A request whose `Origin` header is not the resource's own origin gets `403`
before its token is looked at, and the endpoint answers no CORS preflight:
pages of other sites cannot call it.

## Configuration

`@mcp/server`, edited with `manage-tool config set`:

| Field | Default | Meaning |
|---|---|---|
| `resource` | `http://localhost:8001/mcp` | The public URL of the MCP endpoint: an `http` or `https` URL without query, fragment or trailing `/`. MCP clients are configured with it, and compare it with the `resource` of the metadata. |
| `clients` | `[]` | The IDs of the OIDC applications whose access tokens the endpoint accepts. |

## Tools

Every operation of every toolset is the tool `<toolset>_<operation>`, with
the operation's description, the schemas of its argument and result, and
its effect as the read-only, destructive and idempotent hints. `app-server`
passes `directory` and `permissions` (`membership`), `applications`
(`connection`) and `torrents` (`torrent`); their READMEs list the
operations.

`tools/list` answers each caller with the tools its toolsets' permission
gates let through now, so a client's model is told of no tool it would be
refused. The list is the caller's own: clients that understand cache hints
are told not to keep or share it.

A tool runs as the member the token was issued for, and the operation
proves the same permission as the gRPC operation it calls: a tool the list
left out answers `permission denied` when called anyway. A failure is a
tool error with a short reason (`permission denied`, `not found`, `invalid
input`, `invalid arguments`, `this operation needs a recent sign-in`,
`internal error`); an unknown tool is a protocol error.

A service account cannot use the endpoint: its access tokens are bound to no
session.

## Files

| File | What it is |
|---|---|
| `src/config.rs` | `@mcp/server` and the resource URI |
| `src/services/access.rs` | `McpAccessService`: admits a request, and renders the metadata |
| `src/rpc/http/mod.rs` | the router: the endpoint behind its admission, and the metadata |
| `src/rpc/http/tools.rs` | the toolsets as an MCP server: the tools, their list per caller, a call |
| `tests/http.rs` | the endpoint end to end, over `membership`'s and `connection`'s toolsets |
