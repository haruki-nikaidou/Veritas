# MCP server

Let an AI assistant work with Veritas through the
[Model Context Protocol](https://modelcontextprotocol.io) (MCP): the
assistant's MCP client signs you in through Veritas, then calls tools as
you, with your permissions.

## How it works

`app-server` serves two endpoints on its
[MCP listener](https://github.com/haruki-nikaidou/Veritas/blob/main/bin/app-server/README.md#mcp-listener)
(`MCP_LISTEN`, modes `mcp` and `all`). `{resource}` below is the public URL
of the MCP endpoint, the `resource` of the setting `@mcp/server`.

| Endpoint | For |
| --- | --- |
| `{resource}` (`/mcp` on the listener) | The MCP endpoint: Streamable HTTP, without sessions. |
| `/.well-known/oauth-protected-resource` followed by the path of `{resource}`, at its origin | The OAuth protected resource metadata (RFC 9728): it names Veritas's OIDC issuer as the authorization server. |

The MCP endpoint is protected by OAuth, with Veritas's own OIDC provider as
the authorization server:

```mermaid
sequenceDiagram
    participant C as MCP client
    participant M as Veritas MCP listener
    participant A as Veritas HTTP listener
    participant W as Veritas web origin

    C->>M: POST /mcp
    M-->>C: 401, WWW-Authenticate names the metadata
    C->>M: GET the metadata
    M-->>C: the issuer
    C->>A: GET /.well-known/openid-configuration
    Note over C,W: the browser: /authorize with PKCE,<br/>sign-in and consent on the web origin
    C->>A: POST /token
    A-->>C: an access token
    C->>M: POST /mcp with the access token
    M-->>C: the tools
```

An access token opens the endpoint while all of this holds:

- the OIDC application it was issued to is listed in `@mcp/server`;
- it has not expired, and the session you signed in with has not ended;
- your account is active, and the application's access rule still admits
  you.

Signing out, or an administrator ending your sessions, closes the endpoint
to the client at once. Using the endpoint does not keep a session alive;
refreshing the token does.

Each MCP client is an OIDC application an administrator registers: clients
cannot register themselves (no dynamic client registration and no client ID
metadata documents). Service accounts cannot use the endpoint.

The endpoint refuses requests from web pages of other origins (`403` for an
`Origin` header other than `{resource}`'s own) and has no CORS, so it is for
desktop and command-line MCP clients, not for MCP clients that run in a
browser tab.

## Tools

A tool does what you could do in the dashboard, and nothing more: it checks
the same permission. The client is listed only the tools you may use now, so
an assistant is not told about what it would be refused; the list follows
your roles the next time the client asks for it.

| Tool | Does | Listed when you |
| --- | --- | --- |
| `directory_me` | Your member ID, username, display name, locale, avatar URL and birthday. | are signed in |
| `directory_my_groups` | Your group memberships, and every group you count as a member of now. | are signed in |
| `directory_group_members` | The members of a group you are a member of, or of a group above it. | are a member of some group |
| `permissions_mine`, `permissions_has` | Your own permissions, and whether you hold one by name. | are signed in |
| `applications_provider_info` | The issuer and endpoints applications are configured with. | hold `connection.applications.read` |
| `applications_list`, `applications_get` | The applications that sign in through Veritas, with their settings. | hold `connection.applications.read` |
| `applications_create` | Register an OIDC, forward-auth or SAML application. | hold `connection.applications.write` |
| `applications_update` | Replace an application's settings. | hold `connection.applications.write` |
| `applications_remove` | Delete an application. | hold `connection.applications.write` |
| `applications_rotate_secret` | Issue a new client secret to a confidential OIDC client. | hold `connection.applications.write` |
| `torrents_search` | Find the [torrent manager](torrent-manager.md)'s torrents by a fuzzy search over their names, titles, categories and attributes. | hold `torrents.base` |
| `torrents_list` | The torrent manager's torrents, with their titles, categories and attributes. | hold `torrents.base` |
| `torrents_add` | Add a torrent from a `.torrent` URL or a magnet link. | also hold `torrents.add` or `torrents.add_arbitrary` |
| `torrents_start`, `torrents_stop`, `torrents_remove` | Start, stop or remove torrents. | also hold `torrents.manage` |
| `bookkeeping_accounts`, `bookkeeping_categories`, `bookkeeping_transactions`, `bookkeeping_upcoming` | Your own [bookkeeping](bookkeeping.md) accounts, the categories, and your own and the family's public transactions and upcoming payments. | hold `bookkeeping.base` |
| `bookkeeping_add_transaction` | Record an expense or income in one of your accounts. | hold `bookkeeping.base` |
| `stream_titles`, `stream_episodes` | The [streaming platform](stream.md)'s titles, and a title's episodes with their subtitles. | hold `stream.base` |
| `stream_create_title`, `stream_create_episode` | Create a title or an episode. | also hold `stream.manage` |
| `stream_submission` | Follow a submission. | also hold `stream.manage` |
| `stream_search_metadata`, `stream_fetch_metadata` | Look a work up at AniDB or TMDB, and read one of its entries. | also hold `stream.manage` |
| `stream_link_title`, `stream_update_title` | Fill in a title's details from such an entry, or change them. | also hold `stream.manage` |
| `stream_update_episode` | Change an episode's number or name. | also hold `stream.manage` |
| `bugs_complain`, `bugs_edit` | Report a bug of these tools, and correct the report for an hour. | hold `ai_agent.use` |
| `bugs_list`, `bugs_get` | The [bug reports](ai-agent.md#bug-reports) of every agent. | hold `ai_agent.use` |

`torrents_add` takes a link from a known source with `torrents.add`, and any
other link only with `torrents.add_arbitrary`.

An operation that takes a file, such as the home agent's `stream.submit`,
`stream.add_subtitle` or `torrents.copy`, is not offered as a tool: its file
is a `FileVFD` or `DirectoryVFD` the agent's script hands over, and an MCP
client has no script runtime and no files to hand.

`applications_create` and `applications_rotate_secret` return a client
secret in their result, the only time it is shown: it passes through the
assistant and its provider. Create confidential clients in the dashboard
when that is not acceptable.

## Connecting a client

1. **Set the public URL.** Publish the MCP listener through your reverse
   proxy and tell Veritas its URL (the default is
   `http://localhost:8001/mcp`):

   ```sh
   manage-tool config set @mcp/server \
     '{"resource":"https://veritas.example.com/mcp","clients":[]}'
   ```

   The proxy forwards `{resource}` to `/mcp` on the listener, and the
   metadata URL (`https://veritas.example.com/.well-known/oauth-protected-resource/mcp`
   here) to the listener, with or without its path.

2. **Register the client.** In the admin console, create an OIDC application
   for the MCP client:

   | Setting | Value |
   | --- | --- |
   | Client type | Public |
   | Redirect URI | The MCP client's callback, from its documentation. For a client on your machine, `http://localhost:<port>/callback` with the port you give it. |
   | Allowed scopes | `openid`, and `offline_access` so the client can refresh its token instead of signing you in again every hour. |

   Then set who may use it in the application's access rule.

3. **Allow the application.** Add its ID (its client ID) to `clients`:

   ```sh
   manage-tool config set @mcp/server \
     '{"resource":"https://veritas.example.com/mcp","clients":["<application id>"]}'
   ```

4. **Add the server to the MCP client**, with `{resource}` as its URL and
   the application's ID as its OAuth client ID. In Claude Code:

   ```sh
   claude mcp add --transport http veritas https://veritas.example.com/mcp \
     --client-id <application id> --callback-port <port>
   ```

   The client opens the browser to sign you in, and then lists the tools.

## Checking it

```sh
curl -si -X POST https://veritas.example.com/mcp | grep -i www-authenticate
# WWW-Authenticate: Bearer resource_metadata="https://veritas.example.com/.well-known/oauth-protected-resource/mcp", scope="openid"

curl -s https://veritas.example.com/.well-known/oauth-protected-resource/mcp
# {"resource":"https://veritas.example.com/mcp","authorization_servers":["https://veritas.example.com"],…}
```

| Symptom | Cause |
| --- | --- |
| `401` with `error="invalid_token"` right after signing in | The application is not in `clients` of `@mcp/server`, or its access rule does not admit you. |
| The client reports a resource mismatch | `resource` in `@mcp/server` is not, byte for byte, the URL the client was given. |
| `403 Forbidden` | The request carries an `Origin` header of another site: a browser-based client. |
| The client cannot find the authorization server | The metadata URL does not reach the MCP listener, or the issuer (`@connection/application_connection`) is not the public URL of the HTTP listener. |
