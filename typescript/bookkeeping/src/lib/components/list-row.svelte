<script lang="ts">
	import type { Snippet } from 'svelte';
	import { ContainedListItem } from 'carbon-components-svelte';

	/**
	 * One item of a Carbon `ContainedList`: an icon (`media`), a `title`
	 * line and a `description` under it, an `aside` at the end (an amount),
	 * and `actions` after it. With an `href` the item is a link to it; an
	 * `indent`ed item is under the one before it.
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

{#snippet content()}
	<div class="row" class:indent>
		{#if media}<span class="media">{@render media()}</span>{/if}
		<div class="text">
			<div class="title">{@render title()}</div>
			{#if description}<div class="description">{@render description()}</div>{/if}
		</div>
		{#if aside}<div class="aside">{@render aside()}</div>{/if}
	</div>
{/snippet}

{#if actions}
	<ContainedListItem {href}>
		{@render content()}
		<svelte:fragment slot="action">
			<div class="actions">{@render actions()}</div>
		</svelte:fragment>
	</ContainedListItem>
{:else}
	<ContainedListItem {href}>{@render content()}</ContainedListItem>
{/if}

<style>
	.row {
		display: flex;
		align-items: center;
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
		flex: 1;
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

	.actions {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}
</style>
