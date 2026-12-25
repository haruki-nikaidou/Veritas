<script lang="ts">
	import { Breadcrumb, BreadcrumbItem, Button, ClickableTile, EmptyState } from 'carbon-components-svelte';
	import { resolve } from '$app/paths';
	import type { Icon } from '#lib/actions.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The page a section of the private sites opens with: the `sites` an
	 * account is set for, each linking to its search, or where to set one.
	 */
	let {
		title,
		icon: SectionIcon,
		sites,
		none,
		manage
	}: {
		title: string;
		icon: Icon;
		sites: { id: string; name: string; href: string }[];
		/** What it says when `sites` is empty. */
		none: string;
		/** Whether the member may set an account. */
		manage: boolean;
	} = $props();
</script>

<div class="scroller">
	<div class="page">
		<Breadcrumb noTrailingSlash>
			<BreadcrumbItem isCurrentPage let:props>
				<span {...props}>{title}</span>
			</BreadcrumbItem>
		</Breadcrumb>
		<h1>{title}</h1>
		{#if sites.length === 0}
			<EmptyState titleText={none} subtitleText={manage ? m.pt_none_manage() : m.pt_none_member()}>
				<svelte:fragment slot="illustration"><SectionIcon size={32} /></svelte:fragment>
				{#if manage}
					<Button size="small" href={resolve('/settings/(manage)/pt')}>{m.nav_settings()}</Button>
				{/if}
			</EmptyState>
		{:else}
			<div class="tiles">
				{#each sites as site (site.id)}
					<ClickableTile href={site.href} icon={SectionIcon}>{site.name}</ClickableTile>
				{/each}
			</div>
		{/if}
	</div>
</div>

<style>
	/* Positioned, as every scroller under the app frame: it holds what Carbon hides inside it. */
	.scroller {
		position: relative;
		overflow-y: auto;
	}

	.page {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
		width: 100%;
		max-width: 80rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	.tiles {
		display: grid;
		grid-template-columns: repeat(auto-fill, minmax(min(16rem, 100%), 1fr));
		gap: var(--cds-spacing-05);
	}

	@media (max-width: 42rem) {
		.page {
			padding: var(--cds-spacing-05) var(--cds-spacing-04);
		}
	}
</style>
