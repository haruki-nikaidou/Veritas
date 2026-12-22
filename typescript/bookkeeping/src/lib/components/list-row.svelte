<script lang="ts">
	import type { Snippet } from 'svelte';
	import { ContainedListItem } from 'carbon-components-svelte';

	/**
	 * One item of a Carbon `ContainedList`: an icon (`media`), a `title`
	 * line and a `description` under it, an `aside` at the end (an amount),
	 * and `actions` after it. With an `href` the item is a link to it, and
	 * has no actions; an `indent`ed item is under the one before it.
	 *
	 * The actions are part of the row rather than in Carbon's `action` slot,
	 * which lays them over the item and keeps room for one icon button only.
	 */
	let {
		href,
		indent = false,
		media,
		title,
		description,
		aside,
		actions
	}: {
		href?: string | undefined;
		indent?: boolean;
		media?: Snippet;
		title: Snippet;
		description?: Snippet;
		aside?: Snippet;
		actions?: Snippet;
	} = $props();
</script>

<ContainedListItem {href}>
	<div class="row" class:indent>
		{#if media}<span class="media">{@render media()}</span>{/if}
		<div class="text">
			<div class="title">{@render title()}</div>
			{#if description}<div class="description">{@render description()}</div>{/if}
		</div>
		{#if aside}<div class="aside">{@render aside()}</div>{/if}
		{#if actions}<div class="actions">{@render actions()}</div>{/if}
	</div>
</ContainedListItem>

<style>
	/* Short of room for the text, the actions go to a line of their own. */
	.row {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--cds-spacing-05);
		min-inline-size: 0;
	}

	.indent {
		padding-inline-start: var(--cds-spacing-07);
	}

	.media {
		display: flex;
		flex-shrink: 0;
		color: var(--cds-icon-secondary);
	}

	.text {
		display: flex;
		flex: 1 1 10rem;
		flex-direction: column;
		gap: var(--cds-spacing-02);
		min-inline-size: 0;
	}

	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: 0;
	}

	.description {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.aside {
		flex-shrink: 0;
		text-align: end;
		font-variant-numeric: tabular-nums;
	}

	/* The block margin keeps a one-line item at Carbon's height: its padding makes room for the buttons. */
	.actions {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-03);
		margin-block: calc(-1 * var(--cds-spacing-03));
	}

	/* A menu after an outlined button is the button's other half: one outline, no gap. */
	.actions :global(.bx--btn--tertiary + .bx--overflow-menu) {
		margin-inline-start: calc(-1 * var(--cds-spacing-03));
		border: 1px solid var(--cds-button-tertiary);
		border-inline-start: 0;
	}

	.actions :global(.bx--btn--tertiary + .bx--overflow-menu .bx--overflow-menu__icon) {
		fill: var(--cds-button-tertiary);
	}
</style>
