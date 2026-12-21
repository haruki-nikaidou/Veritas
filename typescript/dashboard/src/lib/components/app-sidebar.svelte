<script lang="ts">
	import { asset, resolve } from '$app/paths';
	import { page } from '$app/state';
	import { BadgeIndicator, SideNav, SideNavItems, SideNavLink } from 'carbon-components-svelte';
	import AiAgent from 'carbon-icons-svelte/lib/AiAgent.svelte';
	import Application from 'carbon-icons-svelte/lib/Application.svelte';
	import Apps from 'carbon-icons-svelte/lib/Apps.svelte';
	import Bot from 'carbon-icons-svelte/lib/Bot.svelte';
	import DataBase from 'carbon-icons-svelte/lib/DataBase.svelte';
	import Devices from 'carbon-icons-svelte/lib/Devices.svelte';
	import Earth from 'carbon-icons-svelte/lib/Earth.svelte';
	import Email from 'carbon-icons-svelte/lib/Email.svelte';
	import EmailNew from 'carbon-icons-svelte/lib/EmailNew.svelte';
	import Group from 'carbon-icons-svelte/lib/Group.svelte';
	import Home from 'carbon-icons-svelte/lib/Home.svelte';
	import Login from 'carbon-icons-svelte/lib/Login.svelte';
	import Notification from 'carbon-icons-svelte/lib/Notification.svelte';
	import Password from 'carbon-icons-svelte/lib/Password.svelte';
	import Plug from 'carbon-icons-svelte/lib/Plug.svelte';
	import RecentlyViewed from 'carbon-icons-svelte/lib/RecentlyViewed.svelte';
	import Report from 'carbon-icons-svelte/lib/Report.svelte';
	import Security from 'carbon-icons-svelte/lib/Security.svelte';
	import TreeViewAlt from 'carbon-icons-svelte/lib/TreeViewAlt.svelte';
	import User from 'carbon-icons-svelte/lib/User.svelte';
	import UserFollow from 'carbon-icons-svelte/lib/UserFollow.svelte';
	import UserMultiple from 'carbon-icons-svelte/lib/UserMultiple.svelte';
	import UserRole from 'carbon-icons-svelte/lib/UserRole.svelte';
	import VirtualPrivateCloud from 'carbon-icons-svelte/lib/VirtualPrivateCloud.svelte';
	import Webhook from 'carbon-icons-svelte/lib/Webhook.svelte';
	import { canOpen, type Abilities, type AdminSection } from '#lib/abilities.js';
	import NavUser from '#lib/components/nav-user.svelte';
	import { linkPath } from '#lib/link-path.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The navigation of a members-only page: the member's own pages, their
	 * connections, then the organization and administration pages they may
	 * open. `open` shows it; the frame decides what that means on this screen.
	 */
	let {
		open = $bindable(),
		memberName,
		memberAvatar,
		abilities,
		unread
	}: {
		open: boolean;
		memberName: string;
		memberAvatar: string | null;
		abilities: Abilities;
		unread: number;
	} = $props();

	interface Link {
		href: string;
		label: string;
		icon: typeof User;
		/** A count to show beside the link, when above zero. */
		badge?: number;
	}

	const home = resolve('/(account)/home');
	const account = resolve('/(account)/account');

	const personal: Link[] = $derived([
		{ href: home, label: m.home_title(), icon: Home },
		{ href: account, label: m.account_title(), icon: User },
		{ href: resolve('/(account)/account/security'), label: m.security_title(), icon: Security },
		{ href: resolve('/(account)/account/sessions'), label: m.sessions_title(), icon: Devices },
		{ href: resolve('/(account)/account/groups'), label: m.groups_title(), icon: Group },
		{
			href: resolve('/(account)/account/notifications'),
			label: m.notifications_title(),
			icon: Notification,
			badge: unread
		},
		{ href: resolve('/(account)/account/activity'), label: m.activity_title(), icon: RecentlyViewed }
	]);

	type AdminLink = Link & { section: AdminSection };

	/** The admin pages of a group the member may open. */
	function permitted(links: AdminLink[]): Link[] {
		return links.filter((link) => canOpen(abilities, link.section));
	}

	const connection: Link[] = $derived([
		{ href: resolve('/(account)/account/apps'), label: m.nav_my_apps(), icon: Apps },
		...permitted([
			{
				section: 'applications',
				href: resolve('/(admin)/admin/applications'),
				label: m.admin_applications(),
				icon: Plug
			},
			{ section: 'access', href: resolve('/(admin)/admin/access'), label: m.admin_access(), icon: Application },
			{
				section: 'service-accounts',
				href: resolve('/(admin)/admin/service-accounts'),
				label: m.admin_service_accounts(),
				icon: Bot
			},
			{
				section: 'upstream',
				href: resolve('/(admin)/admin/upstream'),
				label: m.admin_upstream(),
				icon: VirtualPrivateCloud
			},
			{ section: 'webhooks', href: resolve('/(admin)/admin/webhooks'), label: m.admin_webhooks(), icon: Webhook },
			{
				section: 'signing-keys',
				href: resolve('/(admin)/admin/signing-keys'),
				label: m.admin_signing_keys(),
				icon: Password
			}
		])
	]);

	const service: Link[] = $derived(
		permitted([
			{ section: 'ai-agent', href: resolve('/(admin)/admin/ai-agent'), label: m.admin_ai_agent(), icon: AiAgent },
			{
				section: 'service-storage',
				href: resolve('/(admin)/admin/service-storage'),
				label: m.admin_service_storage(),
				icon: DataBase
			}
		])
	);

	const organization: Link[] = $derived(
		permitted([
			{ section: 'members', href: resolve('/(admin)/admin/members'), label: m.admin_members(), icon: UserMultiple },
			{ section: 'groups', href: resolve('/(admin)/admin/groups'), label: m.admin_groups(), icon: TreeViewAlt },
			{ section: 'roles', href: resolve('/(admin)/admin/roles'), label: m.admin_roles(), icon: UserRole },
			{
				section: 'invitations',
				href: resolve('/(admin)/admin/invitations'),
				label: m.admin_invitations(),
				icon: EmailNew
			},
			{
				section: 'join-requests',
				href: resolve('/(admin)/admin/join-requests'),
				label: m.admin_join_requests(),
				icon: UserFollow
			}
		])
	);

	const administration: Link[] = $derived(
		permitted([
			{ section: 'site', href: resolve('/(admin)/admin/site'), label: m.admin_site(), icon: Earth },
			{ section: 'mail', href: resolve('/(admin)/admin/mail'), label: m.admin_mail(), icon: Email },
			{ section: 'sign-in', href: resolve('/(admin)/admin/sign-in'), label: m.admin_sign_in(), icon: Login },
			{ section: 'audit', href: resolve('/(admin)/admin/audit'), label: m.admin_audit(), icon: Report }
		])
	);

	/** A link is current on its page and the pages under it; the account page only on itself. */
	function current(href: string): boolean {
		const path = page.url.pathname;
		const target = linkPath(href);
		return href === account ? path === target : path === target || path.startsWith(`${target}/`);
	}
</script>

<!-- A labelled list of links; Carbon's side navigation has no group heading of its own. -->
{#snippet group(id: string, label: string, items: Link[])}
	{#if items.length > 0}
		<li class="group">
			<span class="label" id="nav-{id}">{label}</span>
			<ul aria-labelledby="nav-{id}">
				{#each items as link (link.href)}
					{#if link.badge}
						<SideNavLink href={link.href} text={link.label} icon={link.icon} isSelected={current(link.href)}>
							<svelte:fragment slot="badge"><BadgeIndicator count={link.badge} /></svelte:fragment>
						</SideNavLink>
					{:else}
						<SideNavLink href={link.href} text={link.label} icon={link.icon} isSelected={current(link.href)} />
					{/if}
				{/each}
			</ul>
		</li>
	{/if}
{/snippet}

<SideNav bind:isOpen={open} ariaLabel={page.data.site.name} border>
	<a href={home} class="brand">
		<img src={asset('logo.svg')} alt="" />
		<span>{page.data.site.name}</span>
	</a>
	<SideNavItems>
		{@render group('personal', m.nav_personal(), personal)}
		{@render group('connection', m.nav_connection(), connection)}
		{@render group('service', m.nav_service(), service)}
		{@render group('organization', m.nav_organization(), organization)}
		{@render group('admin', m.nav_admin(), administration)}
	</SideNavItems>
	<div class="foot">
		<NavUser {memberName} {memberAvatar} />
	</div>
</SideNav>

<style>
	.brand {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-04);
		height: var(--cds-spacing-09);
		padding-inline: var(--cds-spacing-05);
		border-block-end: 1px solid var(--cds-border-subtle);
		color: var(--cds-text-primary);
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		text-decoration: none;
	}

	.brand:focus-visible {
		outline: 2px solid var(--cds-focus);
		outline-offset: -2px;
	}

	.brand img {
		flex-shrink: 0;
		width: var(--cds-spacing-06);
		height: var(--cds-spacing-06);
	}

	.brand span {
		overflow: hidden;
		text-overflow: ellipsis;
		white-space: nowrap;
	}

	.group + .group {
		margin-block-start: var(--cds-spacing-05);
	}

	.label {
		display: block;
		padding: var(--cds-spacing-03) var(--cds-spacing-05);
		color: var(--cds-text-secondary);
		font-size: var(--cds-label-01-font-size);
		line-height: var(--cds-label-01-line-height);
		letter-spacing: var(--cds-label-01-letter-spacing);
	}

	.foot {
		flex-shrink: 0;
		border-block-start: 1px solid var(--cds-border-subtle);
	}
</style>
