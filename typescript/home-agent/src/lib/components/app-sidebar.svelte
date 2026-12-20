<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import {
		IconBook,
		IconBrain,
		IconLogout,
		IconMessagePlus,
		IconSelector,
		IconSettings,
		IconSunMoon,
		IconUser,
		IconUserCircle,
		type Icon
	} from '@tabler/icons-svelte';
	import { userPrefersMode } from 'mode-watcher';
	import Deferred from '#lib/components/deferred.svelte';
	import * as Avatar from '#lib/components/ui/avatar/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Sidebar from '#lib/components/ui/sidebar/index.js';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';
	import { sessions } from '#lib/sessions.remote.js';

	/**
	 * The application's sidebar: a new conversation, the member's sessions by
	 * last update, the skill, memory and settings pages, and the user menu.
	 */
	let { data }: { data: App.PageData } = $props();

	const sidebar = Sidebar.useSidebar();

	let signOut: HTMLFormElement;

	const links = $derived<{ href: string; label: string; icon: Icon }[]>([
		{ href: resolve('/skills'), label: m.nav_skills(), icon: IconBook },
		{ href: resolve('/memory'), label: m.nav_memory(), icon: IconBrain },
		...(data.can.manage ? [{ href: resolve('/settings'), label: m.nav_settings(), icon: IconSettings }] : [])
	]);

	/** Whether `href` is this page or, but for the start page, one under it. */
	function isCurrent(href: string): boolean {
		const path = linkPath(href);
		return path === '/' ? page.url.pathname === '/' : page.url.pathname === path || page.url.pathname.startsWith(`${path}/`);
	}

	/** A link closes the sidebar's sheet on a narrow screen. */
	const closeSheet = () => sidebar.setOpenMobile(false);
</script>

<form bind:this={signOut} method="POST" action={resolve('/sign-out')} class="hidden"></form>

<Sidebar.Root>
	<Sidebar.Header>
		<a href={resolve('/')} class="flex min-w-0 items-center gap-2 px-2 py-1" onclick={closeSheet}>
			<img src={asset('logo.svg')} alt="" class="size-6" />
			<span class="truncate font-semibold">{data.site.name}</span>
			<span class="truncate text-muted-foreground">{m.app_title()}</span>
		</a>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<Sidebar.MenuButton variant="outline" isActive={isCurrent(resolve('/'))}>
					{#snippet child({ props })}
						<a href={resolve('/')} {...props} onclick={closeSheet}>
							<IconMessagePlus />
							<span>{m.nav_new_conversation()}</span>
						</a>
					{/snippet}
				</Sidebar.MenuButton>
			</Sidebar.MenuItem>
		</Sidebar.Menu>
	</Sidebar.Header>
	<Sidebar.Content>
		<Sidebar.Group>
			<Sidebar.GroupContent>
				<Sidebar.Menu>
					{#each links as link (link.href)}
						<Sidebar.MenuItem>
							<Sidebar.MenuButton isActive={isCurrent(link.href)}>
								{#snippet child({ props })}
									<a href={link.href} {...props} onclick={closeSheet}>
										<link.icon />
										<span>{link.label}</span>
									</a>
								{/snippet}
							</Sidebar.MenuButton>
						</Sidebar.MenuItem>
					{/each}
				</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Sidebar.Group>
		<Sidebar.Group>
			<Sidebar.GroupLabel>{m.nav_conversations()}</Sidebar.GroupLabel>
			<Sidebar.GroupContent>
				<Deferred value={sessions()}>
					{#snippet skeleton()}
						<Sidebar.Menu>
							{#each { length: 5 }, row (row)}
								<Sidebar.MenuItem><Sidebar.MenuSkeleton /></Sidebar.MenuItem>
							{/each}
						</Sidebar.Menu>
					{/snippet}
					{#snippet children(listed)}
						{#if listed.length === 0}
							<p class="px-2 text-sm text-muted-foreground">{m.nav_no_conversations()}</p>
						{:else}
							<Sidebar.Menu>
								{#each listed as session (session.id)}
									{@const href = resolve('/s/[id]', { id: session.id })}
									<Sidebar.MenuItem>
										<Sidebar.MenuButton isActive={isCurrent(href)}>
											{#snippet child({ props })}
												<a {href} {...props} onclick={closeSheet}>
													<span class="truncate">{session.title || m.nav_new_conversation()}</span>
												</a>
											{/snippet}
										</Sidebar.MenuButton>
									</Sidebar.MenuItem>
								{/each}
							</Sidebar.Menu>
						{/if}
					{/snippet}
				</Deferred>
			</Sidebar.GroupContent>
		</Sidebar.Group>
	</Sidebar.Content>
	<Sidebar.Footer>
		<Sidebar.Menu>
			<Sidebar.MenuItem>
				<DropdownMenu.Root>
					<DropdownMenu.Trigger>
						{#snippet child({ props })}
							<Sidebar.MenuButton {...props} size="lg">
								<Avatar.Root size="sm">
									{#if data.memberAvatar !== null}
										<!-- A member-given URL on another origin. -->
										<Avatar.Image src={data.memberAvatar} alt="" referrerpolicy="no-referrer" />
									{/if}
									<Avatar.Fallback><IconUserCircle /></Avatar.Fallback>
								</Avatar.Root>
								<span class="truncate">{data.memberName}</span>
								<IconSelector class="ms-auto" />
							</Sidebar.MenuButton>
						{/snippet}
					</DropdownMenu.Trigger>
					<DropdownMenu.Content class="min-w-56" side="top" align="start">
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
			</Sidebar.MenuItem>
		</Sidebar.Menu>
	</Sidebar.Footer>
	<Sidebar.Rail />
</Sidebar.Root>
