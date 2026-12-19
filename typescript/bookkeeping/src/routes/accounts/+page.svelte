<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconBuildingBank, IconDots, IconPencil, IconTrash, IconWallet } from '@tabler/icons-svelte';
	import AccountDialog from '#lib/components/account-dialog.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InstitutionDialog from '#lib/components/institution-dialog.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { accountList, deleteInstitution } from '#lib/accounts.remote.js';
	import { accountLabel, exponentOf, type AccountView, type InstitutionView } from '#lib/books.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data: layout }: PageProps = $props();

	const data = $derived({ ...layout, ...(await accountList({ all: layout.all })) });

	let selected = $state<InstitutionView | null>(null);
	let renameOpen = $state(false);
	let deleteOpen = $state(false);

	type Section = { institution: InstitutionView; accounts: AccountView[]; total: number };
	type Group = { name: string; sections: Section[]; unassigned: AccountView[]; institutions: number };

	/**
	 * Accounts in use: by owner when everyone's are shown, then by
	 * institution, those at none last. An institution without any account
	 * shows, to be filled or deleted; one whose accounts are all archived
	 * does not.
	 */
	const groups = $derived.by(() => {
		const owners = new Map<string, { name: string; institutions: InstitutionView[]; accounts: AccountView[] }>();
		const ownerOf = (id: string, name: string) => {
			const key = data.all ? id : '';
			let owner = owners.get(key);
			if (owner === undefined) owners.set(key, (owner = { name, institutions: [], accounts: [] }));
			return owner;
		};
		for (const institution of data.institutions) {
			ownerOf(institution.ownerId, institution.ownerName).institutions.push(institution);
		}
		for (const account of data.accounts) ownerOf(account.ownerId, account.ownerName).accounts.push(account);

		const result: Group[] = [];
		for (const owner of owners.values()) {
			const known = new Set(owner.institutions.map((i) => i.id));
			const sections: Section[] = [];
			for (const institution of owner.institutions) {
				const held = owner.accounts.filter((a) => a.institutionId === institution.id);
				const accounts = held.filter((a) => !a.archived);
				if (held.length > 0 && accounts.length === 0) continue;
				sections.push({ institution, accounts, total: accounts.reduce((sum, a) => sum + a.baseBalance, 0) });
			}
			const unassigned = owner.accounts.filter(
				(a) => !a.archived && (a.institutionId === null || !known.has(a.institutionId))
			);
			if (sections.length === 0 && unassigned.length === 0) continue;
			result.push({ name: owner.name, sections, unassigned, institutions: owner.institutions.length });
		}
		return result;
	});
	const archived = $derived(data.accounts.filter((a) => a.archived));
	const base = $derived(data.currencies.find((c) => c.isBase));

	const choose = (institution: InstitutionView, open: () => void) => {
		selected = institution;
		open();
	};
</script>

<!-- `labelled`: outside an institution's section, an account is named with its institution. -->
{#snippet list(accounts: AccountView[], labelled: boolean)}
	<Item.Group class="gap-2">
		{#each accounts as account (account.id)}
			<Item.Root variant="outline" size="sm">
				{#snippet child({ props })}
					<a href={resolve('/accounts/[id]', { id: account.id })} {...props}>
						<Item.Media variant="icon"><IconWallet /></Item.Media>
						<Item.Content class="min-w-0">
							<Item.Title>
								<span class="truncate">{labelled ? accountLabel(account) : account.name}</span>
								{#if account.archived}<Badge variant="outline">{m.account_archived()}</Badge>{/if}
							</Item.Title>
							<Item.Description>{accountKindLabel(account.kind)} · {account.currency}</Item.Description>
						</Item.Content>
						<span class="tabular-nums">
							{formatAmount(account.balance, account.currency, exponentOf(data.currencies, account.currency))}
						</span>
					</a>
				{/snippet}
			</Item.Root>
		{/each}
	</Item.Group>
{/snippet}

{#snippet heading(text: string)}
	<svelte:element this={data.all ? 'h3' : 'h2'} class="min-w-0 truncate font-medium">{text}</svelte:element>
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center justify-between gap-x-4 gap-y-2">
			<h1 class="text-2xl font-semibold">{m.nav_accounts()}</h1>
			<div class="flex flex-wrap gap-2">
				<AccountDialog
					label={m.account_add()}
					currencies={data.currencies}
					institutions={data.institutions}
					owner={data.all}
				/>
				<Button href={resolve('/accounts/investments/new')} variant="outline" size="sm">{m.investment_add()}</Button>
				<InstitutionDialog label={m.institution_add()} owner={data.all} />
			</div>
		</div>
		{#if data.accounts.length === 0 && data.institutions.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><IconWallet /></Empty.Media>
					<Empty.Title>{m.account_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{/if}
		{#each groups as group, i (i)}
			<section class="flex flex-col gap-4">
				{#if data.all}<h2 class="font-semibold">{group.name}</h2>{/if}
				{#each group.sections as section (section.institution.id)}
					<section class="flex flex-col gap-2">
						<div class="flex items-center gap-2">
							<IconBuildingBank class="size-4 shrink-0 text-muted-foreground" />
							{@render heading(section.institution.name)}
							{#if base !== undefined && section.accounts.length > 0}
								<span class="ms-auto text-sm whitespace-nowrap text-muted-foreground tabular-nums">
									{m.home_total({ amount: formatAmount(section.total, base.code, base.exponent) })}
								</span>
							{/if}
							<DropdownMenu.Root>
								<DropdownMenu.Trigger>
									{#snippet child({ props })}
										<Button
											{...props}
											variant="ghost"
											size="icon-sm"
											class={section.accounts.length > 0 && base !== undefined ? '' : 'ms-auto'}
											aria-label={m.actions()}
										>
											<IconDots />
										</Button>
									{/snippet}
								</DropdownMenu.Trigger>
								<DropdownMenu.Content align="end">
									<DropdownMenu.Item onSelect={() => choose(section.institution, () => (renameOpen = true))}>
										<IconPencil />{m.institution_rename_action()}
									</DropdownMenu.Item>
									<DropdownMenu.Item
										variant="destructive"
										onSelect={() => choose(section.institution, () => (deleteOpen = true))}
									>
										<IconTrash />{m.delete()}
									</DropdownMenu.Item>
								</DropdownMenu.Content>
							</DropdownMenu.Root>
						</div>
						{#if section.accounts.length === 0}
							<p class="rounded-md border border-dashed px-3 py-2.5 text-sm text-muted-foreground">
								{m.institution_empty()}
							</p>
						{:else}
							{@render list(section.accounts, false)}
						{/if}
					</section>
				{/each}
				{#if group.unassigned.length > 0}
					<section class="flex flex-col gap-2">
						{#if group.institutions > 0}{@render heading(m.institution_unassigned())}{/if}
						{@render list(group.unassigned, false)}
					</section>
				{/if}
			</section>
		{/each}
		{#if archived.length > 0}
			<details class="flex flex-col gap-2">
				<summary class="cursor-pointer text-sm text-muted-foreground">
					{m.account_archived_count({ count: archived.length })}
				</summary>
				<div class="pt-2">{@render list(archived, true)}</div>
			</details>
		{/if}
	</div>
</div>

{#if selected !== null}
	{#key selected.id}
		<InstitutionDialog institution={selected} bind:open={renameOpen} />
	{/key}
	<ConfirmForm
		form={deleteInstitution.for(selected.id)}
		title={m.institution_delete_title({ name: selected.name })}
		description={m.institution_delete_description()}
		confirm={m.delete()}
		success={() => m.done_institution_deleted()}
		bind:open={deleteOpen}
	/>
{/if}
