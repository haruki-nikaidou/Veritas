<script lang="ts">
	import './layout.css';
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { IconLogout, IconSunMoon, IconUser, IconUserCircle } from '@tabler/icons-svelte';
	import { ModeWatcher, userPrefersMode } from 'mode-watcher';
	import * as Avatar from '#lib/components/ui/avatar/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import { Toaster } from '#lib/components/ui/sonner/index.js';
	import * as Tooltip from '#lib/components/ui/tooltip/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { LayoutProps } from './$types';

	let { data, children }: LayoutProps = $props();

	let signOut: HTMLFormElement;
</script>

<svelte:head>
	<link rel="icon" type="image/svg+xml" href={asset('logo.svg')} />
	<title>{m.app_title()} · {data.site.name}</title>
</svelte:head>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} class="hidden"></form>

<Tooltip.Provider>
	<div class="flex h-svh flex-col">
		<header class="flex h-12 shrink-0 items-center gap-4 border-b px-4">
			<a href={resolve('/')} class="flex items-center gap-2">
				<img src={asset('logo.svg')} alt="" class="size-6" />
				<span class="font-semibold">{data.site.name}</span>
				<span class="text-muted-foreground">{m.app_title()}</span>
			</a>
			<nav class="flex items-center gap-1">
				<Button href={resolve('/')} variant={page.route.id === '/' ? 'secondary' : 'ghost'} size="sm">
					{m.nav_torrents()}
				</Button>
				{#if data.can.manage}
					<Button
						href={resolve('/settings')}
						variant={page.route.id === '/settings' ? 'secondary' : 'ghost'}
						size="sm"
					>
						{m.nav_settings()}
					</Button>
				{/if}
			</nav>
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
							<span class="truncate">{data.memberName}</span>
						</Button>
					{/snippet}
				</DropdownMenu.Trigger>
				<DropdownMenu.Content class="min-w-56" align="end">
					<DropdownMenu.Group>
						<DropdownMenu.Label class="truncate">{data.memberName}</DropdownMenu.Label>
					</DropdownMenu.Group>
					<DropdownMenu.Separator />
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
