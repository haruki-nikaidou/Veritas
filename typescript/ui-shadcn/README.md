# ui-shadcn

The component library of the relaxed, playful web apps (`home-agent` and
`stream`): [shadcn-svelte](https://shadcn-svelte.com/) components (bits-ui
behaviour, Hugeicons) drawn with the stylesheets of
[`@heroui/styles`](https://heroui.com/) on HeroUI's Coinbase theme, in Inter.
The apps that feel like work use Carbon instead; `AGENTS.md` says which app
uses which.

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

The components started as shadcn-svelte's source and are owned here. Their
names, props and `data-slot`s are shadcn-svelte's; their classes are HeroUI's
(`button button--primary`), and what HeroUI has no block for uses Tailwind
utilities on HeroUI's colours (`bg-surface`, `text-muted`, `bg-accent`).
shadcn's colours (`bg-card`, `text-muted-foreground`, `bg-primary`) do not
exist, and `accent` is the brand colour, not a hover fill (that is `default`).

- `src/theme.css` imports the stylesheet of each HeroUI block in use. A
  component that uses another block adds its import there, in the order of
  HeroUI's `components/index.css`.
- `src/lib/hero.ts` translates bits-ui's state attributes into the ones
  HeroUI's rules select. A component whose HeroUI block reacts to state spreads
  `heroState` (controls, items) or `heroOverlay` (floating and modal content)
  on the element of its `child` snippet.
- `@heroui/styles` is pinned to an exact version, because the class names and
  attributes it styles are what the components are written against.

To add a component, run the CLI in this directory, which has the
`components.json`, add any package it names to `dependencies`, and restyle what
it wrote:

```sh
bunx --bun shadcn-svelte@latest add <component> --no-deps
```

Do not run its `update`: it would undo the restyle, and `slider`'s
`thumbLabel` and `thumbValueText` (the thumbs' `aria-label` and
`aria-valuetext`).

`bun run check` type-checks the package.
