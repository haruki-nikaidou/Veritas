<script lang="ts" module>
	import type { IconComponent } from 'carbon-components-svelte/src/utils/icon-component.js';

	/** A section of an app, linked from its header. */
	export interface Section {
		href: string;
		label: string;
		icon: IconComponent;
		/** Whether the page is in this section. */
		current: boolean;
	}
</script>

<script lang="ts">
	import type { Snippet } from 'svelte';
	import {
		Header,
		HeaderNav,
		HeaderNavItem,
		HeaderUtilities,
		MenuButton,
		SideNav,
		SideNavItems,
		SideNavLink,
		SkipToContent,
		UserAvatar
	} from 'carbon-components-svelte';

	/**
	 * The frame of an app whose sections are in its header: Carbon's UI shell
	 * header with the app's name, its sections and the member's menu, and the
	 * page under it, which scrolls itself. Below Carbon's `lg` breakpoint
	 * (66rem) the sections are in a side navigation the header opens.
	 *
	 * An element of the page that scrolls is `position: relative`. Carbon
	 * hides a label by taking it out of flow where it stands, so under a
	 * scroller that is not positioned the label is laid out against the
	 * document: the document grows as long as the scrolled content and gets
	 * a scroll bar of its own, which moves the whole frame out of sight.
	 */
	let {
		siteName,
		appName,
		home,
		logo,
		sections,
		memberName,
		memberAvatar,
		menu,
		toggleLabel,
		skipLabel,
		children
	}: {
		siteName: string;
		appName: string;
		/** Where the names link to. */
		home: string;
		/** The logo's URL. */
		logo: string;
		sections: Section[];
		memberName: string;
		memberAvatar: string | null;
		/** The items of the member's menu. */
		menu: Snippet;
		/** The accessible name of the side navigation's button. */
		toggleLabel: string;
		/** The text of the link that skips the header. */
		skipLabel: string;
		children: Snippet;
	} = $props();

	let sideNavOpen = $state(false);
</script>

<!-- More than five sections fit a header of 66rem only without their icons. -->
<div class="frame" class:crowded={sections.length > 5}>
	<Header
		href={home}
		companyName={siteName}
		platformName={appName}
		ariaLabelMenu={toggleLabel}
		expandedByDefault={false}
		bind:isSideNavOpen={sideNavOpen}
	>
		<svelte:fragment slot="skipToContent"><SkipToContent>{skipLabel}</SkipToContent></svelte:fragment>
		<svelte:fragment slot="company">
			<img src={logo} alt="" />
			<span class="site">{siteName}</span>
		</svelte:fragment>
		<HeaderNav aria-label={appName}>
			{#each sections as section (section.href)}
				<HeaderNavItem href={section.href} text={section.label} icon={section.icon} isSelected={section.current} />
			{/each}
		</HeaderNav>
		<HeaderUtilities>
			<MenuButton kind="ghost" size="lg" labelText={memberName} intrinsicAlign="end" class="member">
				<svelte:fragment slot="labelChildren">
					<UserAvatar
						size="sm"
						image={memberAvatar ?? undefined}
						imageDescription=""
						imageAttributes={{ referrerpolicy: 'no-referrer' }}
					/>
					<span class="member-name">{memberName}</span>
				</svelte:fragment>
				{@render menu()}
			</MenuButton>
		</HeaderUtilities>
	</Header>
	<SideNav bind:isOpen={sideNavOpen} ariaLabel={appName} border>
		<SideNavItems>
			{#each sections as section (section.href)}
				<SideNavLink
					href={section.href}
					text={section.label}
					icon={section.icon}
					isSelected={section.current}
					on:click={() => (sideNavOpen = false)}
				/>
			{/each}
		</SideNavItems>
	</SideNav>
	<main id="main-content">
		{@render children()}
	</main>
</div>

<style>
	/* Carbon's header is fixed over the top of the page, 3rem high. */
	.frame {
		display: flex;
		flex-direction: column;
		block-size: 100svh;
		padding-block-start: var(--cds-spacing-09);
	}

	main {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-block-size: 0;
	}

	/* Short of room, the site's name is cut off before anything else in the header. */
	.frame :global(.bx--header__name) {
		min-inline-size: 0;
		white-space: nowrap;
	}

	.frame :global(.bx--header__name--prefix) {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: var(--cds-spacing-06);
		margin-inline-end: var(--cds-spacing-02);
	}

	img {
		flex-shrink: 0;
		inline-size: var(--cds-spacing-06);
		block-size: var(--cds-spacing-06);
	}

	.site,
	.member-name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.frame :global(.bx--header__menu-toggle),
	.frame :global(.bx--header__nav) {
		flex-shrink: 0;
	}

	.frame :global(.bx--header__global) {
		flex: 1 0 auto;
	}

	.frame :global(.member) {
		max-inline-size: 14rem;
	}

	.member-name {
		margin-inline-start: var(--cds-spacing-03);
	}

	@media (max-width: 79.98rem) {
		.crowded :global(.bx--header__nav svg) {
			display: none;
		}

		.frame :global(.member) {
			max-inline-size: 10rem;
		}
	}

	/* The header has the sections. Until it hydrates, the side navigation would show here. */
	@media (min-width: 66rem) {
		.frame :global(.bx--side-nav) {
			display: none;
		}
	}

	/* Narrow screens show the member's avatar only; the name stays for screen readers. */
	@media (max-width: 42rem) {
		.member-name {
			position: absolute;
			inline-size: 1px;
			block-size: 1px;
			clip-path: inset(50%);
		}
	}
</style>
