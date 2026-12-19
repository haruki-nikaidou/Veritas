<script lang="ts">
	import './layout.css';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		IconCalendarEvent,
		IconCategory,
		IconChartBar,
		IconHome,
		IconListDetails,
		IconLogout,
		IconSettings,
		IconSunMoon,
		IconUser,
		IconUserCircle,
		IconUsers,
		IconWallet,
		type Icon
	} from '@tabler/icons-svelte';
	import { ModeWatcher, userPrefersMode } from 'mode-watcher';
	import * as Avatar from '#lib/components/ui/avatar/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as NavigationMenu from '#lib/components/ui/navigation-menu/index.js';
	import { navigationMenuTriggerStyle } from '#lib/components/ui/navigation-menu/navigation-menu-trigger.svelte';
	import { Toaster } from '#lib/components/ui/sonner/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;
	let viewForm = $state<HTMLFormElement>();

	type Tab = '/' | '/transactions' | '/accounts' | '/scheduled' | '/categories' | '/statistics' | '/settings';

	/** The application's tabs; Settings only for a member who manages currencies. */
	const tabs = $derived<{ href: Tab; label: string; icon: Icon }[]>([
		{ href: '/', label: m.nav_home(), icon: IconHome },
		{ href: '/transactions', label: m.nav_transactions(), icon: IconListDetails },
		{ href: '/accounts', label: m.nav_accounts(), icon: IconWallet },
		{ href: '/scheduled', label: m.nav_scheduled(), icon: IconCalendarEvent },
		{ href: '/categories', label: m.nav_categories(), icon: IconCategory },
		{ href: '/statistics', label: m.nav_statistics(), icon: IconChartBar },
		...(data.can.control ? [{ href: '/settings' as const, label: m.nav_settings(), icon: IconSettings }] : [])
	]);

	/** Whether `tab` is the page's tab: `/accounts/[id]` is under Accounts. */
	function isCurrent(tab: Tab): boolean {
		const route = page.route.id ?? '';
		return tab === '/' ? route === '/' : route === tab || route.startsWith(`${tab}/`);
	}

	// Follows the page's data, which the menu item's post reloads.
	let all = $derived(data.all);
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} class="hidden"></form>
{#if data.can.control}
	<!-- A full page load: every page loads again with the other books. -->
	<form bind:this={viewForm} method="POST" action={resolve('/view')} class="hidden">
		<input type="hidden" name="all" value={all ? '1' : ''} />
	</form>
{/if}

<Tooltip.Provider>
	<div class="flex h-svh flex-col">
		<header class="flex h-12 shrink-0 items-center gap-4 border-b px-4 max-sm:gap-2 max-sm:px-2">
			<a href={resolve('/')} class="flex min-w-0 items-center gap-2">
				<img src={asset('logo.svg')} alt="" class="size-6" />
				<span class="truncate font-semibold max-sm:sr-only">{data.site.name}</span>
				<span class="text-muted-foreground max-md:hidden">{m.app_title()}</span>
			</a>
			<!-- Narrow screens show the tabs' icons only; the label stays for screen readers. -->
			<NavigationMenu.Root viewport={false} class="min-w-0 flex-initial overflow-x-auto">
				<NavigationMenu.List class="gap-1">
					{#each tabs as tab (tab.href)}
						<NavigationMenu.Item>
							<NavigationMenu.Link
								href={resolve(tab.href)}
								active={isCurrent(tab.href)}
								class={navigationMenuTriggerStyle({ class: 'max-sm:px-2' })}
								title={tab.label}
							>
								<tab.icon />
								<span class="max-sm:sr-only">{tab.label}</span>
							</NavigationMenu.Link>
						</NavigationMenu.Item>
					{/each}
				</NavigationMenu.List>
			</NavigationMenu.Root>
			<DropdownMenu.Root>
				<DropdownMenu.Trigger>
					{#snippet child({ props })}
						<Button {...props} variant="ghost" size="sm" class="ms-auto max-w-56">
							<Avatar.Root size="sm" data-icon="inline-start">
								{#if data.memberAvatar !== null}
									<!-- A member-given URL on another origin. -->
									<Avatar.Image src={data.memberAvatar} alt="" referrerpolicy="no-referrer" />
								{/if}
								<Avatar.Fallback><IconUserCircle /></Avatar.Fallback>
							</Avatar.Root>
							<span class="truncate max-sm:sr-only">{data.memberName}</span>
						</Button>
					{/snippet}
				</DropdownMenu.Trigger>
				<DropdownMenu.Content class="min-w-56" align="end">
					<DropdownMenu.Group>
						<DropdownMenu.Label class="truncate">{data.memberName}</DropdownMenu.Label>
					</DropdownMenu.Group>
					<DropdownMenu.Separator />
					{#if data.can.control}
						<DropdownMenu.Group>
							<DropdownMenu.CheckboxItem
								bind:checked={
									() => all,
									(next) => {
										all = next;
										queueMicrotask(() => viewForm?.requestSubmit());
									}
								}
							>
								<IconUsers />
								{m.nav_everyone()}
							</DropdownMenu.CheckboxItem>
						</DropdownMenu.Group>
						<DropdownMenu.Separator />
					{/if}
					<DropdownMenu.Group>
						<DropdownMenu.Item>
							{#snippet child({ props })}
								<!-- The account pages are the dashboard's, on another origin. -->
								<a href="{data.site.webOrigin}/account" rel="external" {...props}>
									<IconUser />
									{m.nav_account()}
								</a>
							{/snippet}
						</DropdownMenu.Item>
						<DropdownMenu.Sub>
							<DropdownMenu.SubTrigger>
								<IconSunMoon />
								{m.nav_theme()}
							</DropdownMenu.SubTrigger>
							<DropdownMenu.SubContent>
								<DropdownMenu.RadioGroup bind:value={userPrefersMode.current}>
									<DropdownMenu.RadioItem value="light">{m.nav_theme_light()}</DropdownMenu.RadioItem>
									<DropdownMenu.RadioItem value="dark">{m.nav_theme_dark()}</DropdownMenu.RadioItem>
									<DropdownMenu.RadioItem value="system">{m.nav_theme_system()}</DropdownMenu.RadioItem>
								</DropdownMenu.RadioGroup>
							</DropdownMenu.SubContent>
						</DropdownMenu.Sub>
					</DropdownMenu.Group>
					<DropdownMenu.Separator />
					<DropdownMenu.Group>
						<DropdownMenu.Item onSelect={() => signOut.requestSubmit()}>
							<IconLogout />
							{m.nav_sign_out()}
						</DropdownMenu.Item>
					</DropdownMenu.Group>
				</DropdownMenu.Content>
			</DropdownMenu.Root>
		</header>
		<main class="flex min-h-0 flex-1 flex-col">
			{@render children()}
		</main>
	</div>
</Tooltip.Provider>

<!-- app.html sets the mode before the first paint: its script carries the CSP nonce. -->
<ModeWatcher disableHeadScriptInjection />
<Toaster />
