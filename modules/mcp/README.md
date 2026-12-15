# `mcp`

A [Model Context Protocol](https://modelcontextprotocol.io) server: an MCP
client (an AI assistant) signs its user in through Veritas and then reads the
user's groups and manages the application registry as that member.
[`docs/mcp.md`](../../docs/mcp.md) says how to connect a client.

It depends on `base`, `membership` and `connection`, and nothing depends on
it. It has no table, event, permission or gRPC service of its own:
`app-server`'s `mcp` worker serves its two HTTP endpoints.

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

A tool runs as the member the token was issued for, behind the same
permission proof as the gRPC operation it calls. A failure is a tool error
with a short reason (`permission denied`, `not found`, `invalid input`,
`this operation needs a recent sign-in`, `internal error`).

| Tool | Does | Needs |
|---|---|---|
| `whoami` | The member's ID, username, display name, locale, avatar URL and birthday. | nothing |
| `list_my_groups` | The member's direct memberships, and every group it counts as a member of now. | nothing |
| `list_group_members` | A page of a group's direct members. | to count as a member of the group now (`membership`'s `IsGroupMember`) |
| `get_provider_info` | The issuer and endpoints applications are configured with. | `connection.applications.read` |
| `list_applications`, `get_application` | The application registry, without secret values. | `connection.applications.read` |
| `create_application` | Register an OIDC, proxy or SAML application. A confidential OIDC client's first secret is in the result, only there. | `connection.applications.write` |
| `update_application` | Replace an application's settings. | `connection.applications.write` |
| `delete_application` | Delete an application. | `connection.applications.write` |
| `rotate_client_secret` | Issue a new client secret; its value is in the result, only there. | `connection.applications.write` |

A service account cannot use the endpoint: its access tokens are bound to no
session.

## Files

| File | What it is |
|---|---|
| `src/config.rs` | `@mcp/server` and the resource URI |
| `src/services/access.rs` | `McpAccessService`: admits a request, and renders the metadata |
| `src/rpc/http/mod.rs` | the router: the endpoint behind its admission, and the metadata |
| `src/rpc/http/tools.rs` | the tools |
| `src/rpc/http/dto.rs` | the tools' arguments and results |
| `tests/http.rs` | the endpoint end to end |
