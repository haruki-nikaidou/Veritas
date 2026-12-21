# ui-shadcn

The component library of the relaxed, playful web apps (`home-agent` and
`stream`): [shadcn-svelte](https://shadcn-svelte.com/) components on the
preset `b50KUt975` (style `maia`, base colour `stone`, Hugeicons, Source
Sans 3), with the theme they are drawn in. The apps that feel like work use
Carbon instead; `AGENTS.md` says which app uses which.

## Using it

An app depends on it with `"ui-shadcn": "workspace:*"` and imports:

| Import | What |
|---|---|
| `ui-shadcn/theme.css` | Tailwind, the theme's colours, radii and font, and a `@source` for these components' classes. An app's global CSS imports it in place of `tailwindcss` |
| `ui-shadcn/<component>` | a component's barrel, e.g. `import * as Dialog from 'ui-shadcn/dialog'`, `import { Button } from 'ui-shadcn/button'` |
| `ui-shadcn/hooks/<hook>` | a hook the components bring, e.g. `ui-shadcn/hooks/use-highlighted-code` |

Icons beside the components are Hugeicons, as in them:
`<HugeiconsIcon icon={…Icon} strokeWidth={2} />` from `@hugeicons/svelte`
and `@hugeicons/core-free-icons`.

## Changing it

The components are shadcn-svelte's source, owned here; run the CLI in this
directory, which has the `components.json`:

```sh
bunx --bun shadcn-svelte@latest add <component> --no-deps
bunx --bun shadcn-svelte@latest update <component>
```

then add any package the command names to `dependencies`. Local changes to
registry code, which `update` would undo:

- `slider`: `thumbLabel` and `thumbValueText`, the thumbs' `aria-label` and
  `aria-valuetext`.

`bun run check` type-checks the package.
