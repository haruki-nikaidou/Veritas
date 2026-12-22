<script lang="ts">
	import 'ui-carbon/styles';
	import { afterNavigate } from '$app/navigation';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		Header,
		HeaderNav,
		HeaderNavItem,
		HeaderUtilities,
		MenuButton,
		MenuDivider,
		MenuItem,
		MenuItemRadioGroup,
		SideNav,
		SideNavItems,
		SideNavLink,
		SkipToContent,
		UserAvatar
	} from 'carbon-components-svelte';
	import Calendar from 'carbon-icons-svelte/lib/Calendar.svelte';
	import Category from 'carbon-icons-svelte/lib/Category.svelte';
	import ChartColumn from 'carbon-icons-svelte/lib/ChartColumn.svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Home from 'carbon-icons-svelte/lib/Home.svelte';
	import ListBulleted from 'carbon-icons-svelte/lib/ListBulleted.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import Settings from 'carbon-icons-svelte/lib/Settings.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import UserAvatarIcon from 'carbon-icons-svelte/lib/UserAvatar.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import Wallet from 'carbon-icons-svelte/lib/Wallet.svelte';
	import { mode, type Mode } from 'ui-carbon/mode';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;
	let viewForm = $state<HTMLFormElement>();

	type Section = '/' | '/transactions' | '/accounts' | '/scheduled' | '/categories' | '/statistics' | '/settings';

	/** The application's sections; Settings only for a member who manages currencies. */
	const sections = $derived<{ href: Section; label: string; icon: typeof Home }[]>([
		{ href: '/', label: m.nav_home(), icon: Home },
		{ href: '/transactions', label: m.nav_transactions(), icon: ListBulleted },
		{ href: '/accounts', label: m.nav_accounts(), icon: Wallet },
		{ href: '/scheduled', label: m.nav_scheduled(), icon: Calendar },
		{ href: '/categories', label: m.nav_categories(), icon: Category },
		{ href: '/statistics', label: m.nav_statistics(), icon: ChartColumn },
		...(data.can.control ? [{ href: '/settings' as const, label: m.nav_settings(), icon: Settings }] : [])
	]);

	/** Whether the page is in `section`: `/accounts/[id]` is under Accounts. */
	function isCurrent(section: Section): boolean {
		const route = page.route.id ?? '';
		return section === '/' ? route === '/' : route === section || route.startsWith(`${section}/`);
	}

	/** The side navigation, which has the sections where the header has no room for them. */
	let sideNavOpen = $state(false);

	afterNavigate(() => {
		sideNavOpen = false;
	});

	const THEMES: { mode: Mode; label: () => string }[] = [
		{ mode: 'light', label: m.nav_theme_light },
		{ mode: 'dark', label: m.nav_theme_dark },
		{ mode: 'system', label: m.nav_theme_system }
	];

	// Follows the page's data, which the menu item's post reloads.
	let all = $derived(data.all);
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} hidden></form>
{#if data.can.control}
	<!-- A full page load: every page loads again with the other books. -->
	<form bind:this={viewForm} method="POST" action={resolve('/view')} hidden>
		<input type="hidden" name="all" value={all ? '1' : ''} />
	</form>
{/if}

<div class="frame">
	<Header
		href={resolve('/')}
		companyName={data.site.name}
		platformName={m.app_title()}
		ariaLabelMenu={m.nav_toggle()}
		expandedByDefault={false}
		bind:isSideNavOpen={sideNavOpen}
	>
		<svelte:fragment slot="skipToContent"><SkipToContent>{m.nav_skip()}</SkipToContent></svelte:fragment>
		<svelte:fragment slot="company">
			<img src={asset('logo.svg')} alt="" />
			<span class="site">{data.site.name}</span>
		</svelte:fragment>
		<HeaderNav aria-label={m.app_title()}>
			{#each sections as section (section.href)}
				<HeaderNavItem
					href={resolve(section.href)}
					text={section.label}
					icon={section.icon}
					isSelected={isCurrent(section.href)}
				/>
			{/each}
		</HeaderNav>
		<HeaderUtilities>
			<MenuButton kind="ghost" size="lg" labelText={data.memberName} intrinsicAlign="end" class="member">
				<svelte:fragment slot="labelChildren">
					<UserAvatar
						size="sm"
						image={data.memberAvatar ?? undefined}
						imageDescription=""
						imageAttributes={{ referrerpolicy: 'no-referrer' }}
						icon={UserAvatarIcon}
					/>
					<span class="member-name">{data.memberName}</span>
				</svelte:fragment>
				{#if data.can.control}
					<MenuItem
						icon={UserMultiple}
						labelText={m.nav_everyone()}
						selectable
						bind:selected={all}
						on:click={() => queueMicrotask(() => viewForm?.requestSubmit())}
					/>
					<MenuDivider />
				{/if}
				<!-- The account pages are the dashboard's, on another origin. -->
				<MenuItem icon={User} labelText={m.nav_account()} on:click={() => location.assign(`${data.site.webOrigin}/account`)} />
				<MenuItem icon={Contrast} labelText={m.nav_theme()}>
					<MenuItemRadioGroup
						labelText={m.nav_theme()}
						bind:selectedId={
							() => `theme-${mode.current}`,
							(id) => (mode.current = THEMES.find((theme) => `theme-${theme.mode}` === id)?.mode ?? 'system')
						}
					>
						{#each THEMES as theme (theme.mode)}
							<MenuItem id="theme-{theme.mode}" labelText={theme.label()} />
						{/each}
					</MenuItemRadioGroup>
				</MenuItem>
				<MenuDivider />
				<MenuItem icon={Logout} labelText={m.nav_sign_out()} on:click={() => signOut.requestSubmit()} />
			</MenuButton>
		</HeaderUtilities>
	</Header>
	<SideNav bind:isOpen={sideNavOpen} ariaLabel={m.app_title()} border>
		<SideNavItems>
			{#each sections as section (section.href)}
				<SideNavLink
					href={resolve(section.href)}
					text={section.label}
					icon={section.icon}
					isSelected={isCurrent(section.href)}
				/>
			{/each}
		</SideNavItems>
	</SideNav>
	<main id="main-content">
		{@render children()}
	</main>
</div>

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />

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

	/* Wide enough for the header's navigation, but not for its icons too. */
	@media (max-width: 79.98rem) {
		.frame :global(.bx--header__nav svg) {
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
