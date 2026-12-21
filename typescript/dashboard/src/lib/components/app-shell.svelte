<script lang="ts">
	import type { Snippet } from 'svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { afterNavigate } from '$app/navigation';
	// Not re-exported from the package's index, but it is the button the side
	// navigation returns focus to when Escape closes it.
	import HamburgerMenu from 'carbon-components-svelte/src/UIShell/HamburgerMenu.svelte';
	import SidePanelClose from 'carbon-icons-svelte/lib/SidePanelClose.svelte';
	import SidePanelOpen from 'carbon-icons-svelte/lib/SidePanelOpen.svelte';
	import type { Abilities } from '#lib/abilities.js';
	import AppSidebar from '#lib/components/app-sidebar.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { SIDEBAR_COOKIE_MAX_AGE, SIDEBAR_COOKIE_NAME } from '#lib/sidebar.js';

	/**
	 * The frame of a members-only page: the side navigation, and the page
	 * beside it. On a wide screen the navigation sits beside the page and
	 * stays open or closed as the member left it; on a narrow one it covers
	 * the page, starts closed, and closes again once a link is followed.
	 */
	let {
		memberName,
		memberAvatar,
		abilities,
		unread,
		sidebarOpen,
		children
	}: {
		memberName: string;
		memberAvatar: string | null;
		abilities: Abilities;
		unread: number;
		sidebarOpen: boolean;
		children: Snippet;
	} = $props();

	// Carbon's side navigation covers the page below its `lg` breakpoint (66rem).
	const narrow = new MediaQuery('max-width: 65.98rem');

	/** Open beside the page on a wide screen, from the cookie until the member toggles it. */
	let wideOpen = $derived(sidebarOpen);
	/** Open over the page on a narrow screen. */
	let narrowOpen = $state(false);
	const open = $derived(narrow.current ? narrowOpen : wideOpen);

	/** Open or close the navigation on this screen; a wide screen keeps the choice for the next page. */
	function setOpen(value: boolean) {
		if (narrow.current) {
			narrowOpen = value;
			return;
		}
		wideOpen = value;
		document.cookie = `${SIDEBAR_COOKIE_NAME}=${value}; path=/; max-age=${SIDEBAR_COOKIE_MAX_AGE}`;
	}

	afterNavigate(() => {
		narrowOpen = false;
	});

	/** Ctrl+B (⌘B) toggles the navigation, as it did before. */
	function shortcut(event: KeyboardEvent) {
		if (event.key !== 'b' || !(event.metaKey || event.ctrlKey)) return;
		event.preventDefault();
		setOpen(!open);
	}
</script>

<svelte:window onkeydown={shortcut} />

<div class="frame" data-wide-open={wideOpen || undefined}>
	<AppSidebar bind:open={() => open, setOpen} {memberName} {memberAvatar} {abilities} {unread} />
	<div class="page">
		<header class="bar">
			<HamburgerMenu
				ariaLabel={m.nav_toggle()}
				iconMenu={SidePanelOpen}
				iconClose={SidePanelClose}
				bind:isOpen={() => open, setOpen}
			/>
		</header>
		<main>
			{@render children()}
		</main>
	</div>
</div>

<style>
	.frame {
		min-height: 100svh;
	}

	/* Carbon places its side navigation under a header; this frame has none above it. */
	.frame :global(.bx--side-nav) {
		top: 0;
	}

	.bar {
		display: flex;
		align-items: center;
		height: var(--cds-spacing-09);
		border-block-end: 1px solid var(--cds-border-subtle);
	}

	main {
		max-width: 64rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	/*
	 * Until it hydrates, the navigation does not know the window's width, so
	 * these rules keep the server's page from showing it where it is closed.
	 */
	@media (min-width: 66rem) {
		.frame[data-wide-open] .page {
			margin-inline-start: 16rem;
		}

		.frame:not([data-wide-open]) :global(.bx--side-nav) {
			visibility: hidden;
		}
	}

	@media (max-width: 65.98rem) {
		:global(html:not([data-hydrated])) .frame :global(.bx--side-nav) {
			visibility: hidden;
		}

		main {
			padding: var(--cds-spacing-06) var(--cds-spacing-05);
		}
	}
</style>
