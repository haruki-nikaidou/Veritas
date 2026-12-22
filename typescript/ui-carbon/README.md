# ui-carbon

The theme of the web apps that feel like work: `dashboard`, `bookkeeping` and
`torrent-manager`. They are drawn with the
[Carbon Design System](https://svelte.carbondesignsystem.com/) in the theme
builder's Indigo preset (`#4f46e5`). Light mode is Gray 10 and dark mode is
Gray 100. The relaxed apps use `ui-shadcn` instead; `AGENTS.md` says which
app uses which.

The apps import Carbon's components directly from `carbon-components-svelte`,
and its icons from `carbon-icons-svelte`. If Carbon has no fitting icon, they
use Lucide (`@lucide/svelte`) instead. If neither has one, they use Iconify
(`@iconify/svelte`), with offline icon data: the content security policy
refuses Iconify's API. This package holds only what the apps share around
them.

## Using it

An app depends on it with `"ui-carbon": "workspace:*"` and wires it in once:

| Where | What |
|---|---|
| `vite.config.ts` | `carbon()` from `ui-carbon/vite`. It rewrites Carbon's `all.css`: it drops the `@font-face` rules, which load IBM Plex from IBM's CDN that the CSP refuses, adds the Indigo tokens for both themes, and puts what is inside a `Tile` on the second layer, so fields and tables in a tile stand out from it (what `<Layer>` around each tile's content would do) |
| root `+layout.svelte` | `import 'ui-carbon/styles'` brings Carbon's CSS, the IBM Plex weights Carbon uses (served from the app's own origin) and `overrides.css`, the few rules where the apps differ from Carbon. The layout also renders `ui-carbon/toaster.svelte` once, and an app whose sections are in its header (`bookkeeping`, `torrent-manager`) puts its pages in `ui-carbon/app-frame.svelte` |
| `app.html` | `<html theme="g10">`, and `<script nonce="%sveltekit.nonce%">%ui-carbon.mode%</script>` in `<head>` |
| `hooks.server.ts` | `transformPageChunk` replaces `%ui-carbon.mode%` with `MODE_SCRIPT` from `ui-carbon/mode-script`, so the theme is set before the first paint |

Then, anywhere in the app:

| Import | What |
|---|---|
| `ui-carbon/mode` | `mode.current`: the member's `'light' \| 'dark' \| 'system'`, kept in `localStorage`. Assigning to it changes the theme |
| `ui-carbon/toast` | `toast.success/error/info(title)`: a Carbon toast notification |

`bun run check` type-checks the package.
