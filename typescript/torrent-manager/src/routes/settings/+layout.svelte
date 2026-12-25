<script lang="ts">
	import { Select, SelectItem, SideNavItems, SideNavLink } from 'carbon-components-svelte';
	import ClosedCaption from 'carbon-icons-svelte/lib/ClosedCaption.svelte';
	import Connect from 'carbon-icons-svelte/lib/Connect.svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import Earth from 'carbon-icons-svelte/lib/Earth.svelte';
	import Locked from 'carbon-icons-svelte/lib/Locked.svelte';
	import Meter from 'carbon-icons-svelte/lib/Meter.svelte';
	import Network_3 from 'carbon-icons-svelte/lib/Network_3.svelte';
	import TagGroup from 'carbon-icons-svelte/lib/TagGroup.svelte';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { Icon } from '#lib/actions.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	interface Entry {
		key: string;
		href: string;
		label: string;
		icon: Icon;
		current: boolean;
	}

	/** The page of one group of qBittorrent's preferences. */
	function preferences(tab: 'downloads' | 'connection' | 'speed' | 'bittorrent', label: string, icon: Icon): Entry {
		const route = '/settings/(manage)/[tab=preferences]';
		return {
			key: tab,
			href: resolve(route, { tab }),
			label,
			icon,
			current: page.route.id === route && page.params.tab === tab
		};
	}

	function entry(
		route:
			| '/settings/(manage)/sources'
			| '/settings/(manage)/pt'
			| '/settings/(manage)/subtitle-sites'
			| '/settings/metadata',
		label: string,
		icon: Icon
	): Entry {
		return { key: route, href: resolve(route), label, icon, current: page.route.id === route };
	}

	const entries = $derived<Entry[]>([
		...(data.can.manage
			? [
					preferences('downloads', m.settings_tab_downloads(), Download),
					preferences('connection', m.settings_tab_connection(), Connect),
					preferences('speed', m.settings_tab_speed(), Meter),
					preferences('bittorrent', m.settings_tab_bittorrent(), Network_3),
					entry('/settings/(manage)/sources', m.settings_sources(), Earth),
					entry('/settings/(manage)/pt', m.settings_pt(), Locked),
					entry('/settings/(manage)/subtitle-sites', m.settings_subtitle_sites(), ClosedCaption)
				]
			: []),
		entry('/settings/metadata', m.nav_metadata(), TagGroup)
	]);

	function open(key: unknown) {
		const chosen = entries.find((entry) => entry.key === key);
		if (chosen !== undefined && !chosen.current) void goto(chosen.href);
	}
</script>

<div class="scroller">
	<div class="page">
		<h1>{m.nav_settings()}</h1>
		<div class="columns">
			<!-- Carbon's links without its `SideNav`, which is fixed to the edge of the window. -->
			<nav class="side" aria-label={m.settings_nav_label()}>
				<SideNavItems>
					{#each entries as entry (entry.key)}
						<SideNavLink href={entry.href} text={entry.label} icon={entry.icon} isSelected={entry.current} />
					{/each}
				</SideNavItems>
			</nav>
			<div class="narrow">
				<Select
					id="settings-section"
					labelText={m.settings_nav_label()}
					selected={entries.find((entry) => entry.current)?.key}
					on:update={(event) => open(event.detail)}
				>
					{#each entries as entry (entry.key)}
						<SelectItem value={entry.key} text={entry.label} />
					{/each}
				</Select>
			</div>
			<div class="content">
				{@render children()}
			</div>
		</div>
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
		max-width: 64rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	.columns {
		display: grid;
		grid-template-columns: 14rem minmax(0, 1fr);
		align-items: start;
		gap: var(--cds-spacing-07);
	}

	.side {
		position: sticky;
		inset-block-start: var(--cds-spacing-05);
	}

	.side :global(.bx--side-nav__items) {
		padding-block: 0;
	}

	.narrow {
		display: none;
	}

	/* Narrow screens choose the section from a select. */
	@media (max-width: 42rem) {
		.page {
			padding: var(--cds-spacing-05) var(--cds-spacing-04);
		}

		.columns {
			grid-template-columns: minmax(0, 1fr);
			gap: var(--cds-spacing-06);
		}

		.side {
			display: none;
		}

		.narrow {
			display: block;
		}
	}
</style>
