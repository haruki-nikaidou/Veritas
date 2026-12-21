<script lang="ts">
	import 'ui-carbon/styles';
	import { MenuButton, MenuDivider, MenuItem, MenuItemRadioGroup, Tab, Tabs, UserAvatar } from 'carbon-components-svelte';
	import Contrast from 'carbon-icons-svelte/lib/Contrast.svelte';
	import Download from 'carbon-icons-svelte/lib/Download.svelte';
	import Logout from 'carbon-icons-svelte/lib/Logout.svelte';
	import Settings from 'carbon-icons-svelte/lib/Settings.svelte';
	import TagGroup from 'carbon-icons-svelte/lib/TagGroup.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import { MediaQuery } from 'svelte/reactivity';
	import { mode, type Mode } from 'ui-carbon/mode';
	import Toaster from 'ui-carbon/toaster.svelte';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import type { Icon } from '#lib/actions.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;

	/** Carbon's `md` breakpoint: narrower screens show the tabs' icons only. */
	const narrow = new MediaQuery('max-width: 42rem');

	/** The application's tabs; Settings only for a member who may change them. */
	const tabs = $derived<{ href: '/' | '/metadata' | '/settings'; label: string; icon: Icon }[]>([
		{ href: '/', label: m.nav_torrents(), icon: Download },
		{ href: '/metadata', label: m.nav_metadata(), icon: TagGroup },
		...(data.can.manage ? [{ href: '/settings' as const, label: m.nav_settings(), icon: Settings }] : [])
	]);
	const current = $derived(tabs.findIndex((tab) => page.route.id === tab.href));

	const MODES = $derived<{ mode: Mode; label: string }[]>([
		{ mode: 'light', label: m.nav_theme_light() },
		{ mode: 'dark', label: m.nav_theme_dark() },
		{ mode: 'system', label: m.nav_theme_system() }
	]);
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} hidden></form>

<div class="frame">
	<header>
		<a href={resolve('/')} class="brand">
			<img src={asset('logo.svg')} alt="" />
			<span class="site">{data.site.name}</span>
			<span class="app">{m.app_title()}</span>
		</a>
		<!-- Narrow screens show the tabs' icons only; the label stays for screen readers and as a tooltip. -->
		<div class="tabs">
			<Tabs navigation selected={Math.max(current, 0)} iconOnly={narrow.current}>
				{#each tabs as tab (tab.href)}
					<Tab href={resolve(tab.href)} label={tab.label} icon={tab.icon} />
				{/each}
			</Tabs>
		</div>
		<div class="member">
			<MenuButton labelText={data.memberName} kind="ghost" size="lg" intrinsicAlign="end">
				<svelte:fragment slot="labelChildren">
					<span class="avatar">
						<UserAvatar
							size="sm"
							image={data.memberAvatar ?? undefined}
							imageDescription=""
							imageAttributes={{ referrerpolicy: 'no-referrer' }}
						/>
						<span class="name">{data.memberName}</span>
					</span>
				</svelte:fragment>
				<!-- The account pages are the dashboard's, on another origin. -->
				<MenuItem
					icon={User}
					labelText={m.nav_account()}
					on:click={() => location.assign(`${data.site.webOrigin}/account`)}
				/>
				<MenuItem icon={Contrast} labelText={m.nav_theme()}>
					<MenuItemRadioGroup labelText={m.nav_theme()} selectedId="theme-{mode.current}">
						{#each MODES as choice (choice.mode)}
							<MenuItem
								id="theme-{choice.mode}"
								labelText={choice.label}
								on:click={() => (mode.current = choice.mode)}
							/>
						{/each}
					</MenuItemRadioGroup>
				</MenuItem>
				<MenuDivider />
				<MenuItem icon={Logout} labelText={m.nav_sign_out()} on:click={() => signOut.requestSubmit()} />
			</MenuButton>
		</div>
	</header>
	<main>
		{@render children()}
	</main>
</div>

<Toaster labelText={m.toast_label()} closeButtonDescription={m.toast_close()} />

<style>
	.frame {
		display: flex;
		flex-direction: column;
		height: 100svh;
	}

	header {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-05);
		height: 3rem;
		padding-inline: var(--cds-spacing-05);
		border-block-end: 1px solid var(--cds-border-subtle);
		background-color: var(--cds-layer);
	}

	.brand {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-width: 0;
		color: var(--cds-text-primary);
		text-decoration: none;
	}

	.brand:focus-visible {
		outline: 2px solid var(--cds-focus);
		outline-offset: 2px;
	}

	.brand img {
		width: 1.5rem;
		height: 1.5rem;
	}

	.site {
		overflow: hidden;
		font-weight: 600;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.app {
		color: var(--cds-text-secondary);
		white-space: nowrap;
	}

	.tabs {
		min-width: 0;
		align-self: flex-end;
	}

	.member {
		margin-inline-start: auto;
		max-width: 14rem;
	}

	.avatar {
		display: inline-flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-width: 0;
	}

	.name {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	main {
		display: flex;
		flex: 1;
		flex-direction: column;
		min-height: 0;
	}

	@media (max-width: 66rem) {
		.app {
			display: none;
		}
	}

	/* Narrow screens keep the logo and icons; the names stay for screen readers. */
	@media (max-width: 42rem) {
		header {
			gap: var(--cds-spacing-03);
			padding-inline: var(--cds-spacing-03);
		}

		.site,
		.name {
			position: absolute;
			width: 1px;
			height: 1px;
			overflow: hidden;
			clip-path: inset(50%);
			white-space: nowrap;
		}
	}
</style>
