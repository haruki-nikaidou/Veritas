<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		Accordion,
		AccordionItem,
		Button,
		ContainedList,
		EmptyState,
		OverflowMenu,
		OverflowMenuItem,
		Tag,
		Text
	} from 'carbon-components-svelte';
	import Building from 'carbon-icons-svelte/lib/Building.svelte';
	import Edit from 'carbon-icons-svelte/lib/Edit.svelte';
	import TrashCan from 'carbon-icons-svelte/lib/TrashCan.svelte';
	import Wallet from 'carbon-icons-svelte/lib/Wallet.svelte';
	import AccountDialog from '#lib/components/account-dialog.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InstitutionDialog from '#lib/components/institution-dialog.svelte';
	import ListRow from '#lib/components/list-row.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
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

<PageTitle parts={[m.nav_accounts()]} />

<!-- `labelled`: outside an institution's section, an account is named with its institution. -->
{#snippet list(accounts: AccountView[], labelled: boolean)}
	<ContainedList>
		{#each accounts as account (account.id)}
			{#snippet media()}<Wallet size={20} />{/snippet}
			{#snippet title()}
				<Text tag="span" type="inherit" lines={1}>{labelled ? accountLabel(account) : account.name}</Text>
				{#if account.archived}<Tag type="outline" size="sm">{m.account_archived()}</Tag>{/if}
			{/snippet}
			{#snippet description()}{accountKindLabel(account.kind)} · {account.currency}{/snippet}
			{#snippet aside()}
				{formatAmount(account.balance, account.currency, exponentOf(data.currencies, account.currency))}
			{/snippet}
			<ListRow href={resolve('/accounts/[id]', { id: account.id })} {media} {title} {description} {aside} />
		{/each}
	</ContainedList>
{/snippet}

{#snippet heading(text: string)}
	<Text tag={data.all ? 'h3' : 'h2'} type="heading-compact-02" lines={1}>{text}</Text>
{/snippet}

<Page size="md">
	<div class="title">
		<Text tag="h1" type="heading-05">{m.nav_accounts()}</Text>
		<div class="buttons">
			<AccountDialog
				label={m.account_add()}
				currencies={data.currencies}
				institutions={data.institutions}
				owner={data.all}
			/>
			<Button href={resolve('/accounts/investments/new')} kind="tertiary" size="small">{m.investment_add()}</Button>
			<InstitutionDialog label={m.institution_add()} owner={data.all} />
		</div>
	</div>
	{#if data.accounts.length === 0 && data.institutions.length === 0}
		<EmptyState size="sm" headingLevel={2} titleText={m.account_none()}>
			<svelte:fragment slot="illustration"><Wallet size={32} /></svelte:fragment>
		</EmptyState>
	{/if}
	{#each groups as group, i (i)}
		<section class="group">
			{#if data.all}<Text tag="h2" type="heading-03">{group.name}</Text>{/if}
			{#each group.sections as section (section.institution.id)}
				<section class="institution">
					<div class="institution-heading">
						<span class="building"><Building /></span>
						{@render heading(section.institution.name)}
						<span class="end">
							{#if base !== undefined && section.accounts.length > 0}
								<Text tag="span" type="body-compact-01" color="secondary" class="total">
									{m.home_total({ amount: formatAmount(section.total, base.code, base.exponent) })}
								</Text>
							{/if}
							<OverflowMenu flipped size="sm" iconDescription={m.actions()}>
								<OverflowMenuItem
									icon={Edit}
									text={m.institution_rename_action()}
									on:click={() => choose(section.institution, () => (renameOpen = true))}
								/>
								<OverflowMenuItem
									danger
									icon={TrashCan}
									text={m.delete()}
									on:click={() => choose(section.institution, () => (deleteOpen = true))}
								/>
							</OverflowMenu>
						</span>
					</div>
					{#if section.accounts.length === 0}
						<p class="empty">{m.institution_empty()}</p>
					{:else}
						{@render list(section.accounts, false)}
					{/if}
				</section>
			{/each}
			{#if group.unassigned.length > 0}
				<section class="institution">
					{#if group.institutions > 0}{@render heading(m.institution_unassigned())}{/if}
					{@render list(group.unassigned, false)}
				</section>
			{/if}
		</section>
	{/each}
	{#if archived.length > 0}
		<Accordion>
			<AccordionItem title={m.account_archived_count({ count: archived.length })}>
				{@render list(archived, true)}
			</AccordionItem>
		</Accordion>
	{/if}
</Page>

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

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-03) var(--cds-spacing-05);
	}

	.buttons {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-03);
	}

	.group {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.institution {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-03);
	}

	.institution-heading {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: 0;
	}

	.building {
		display: flex;
		flex-shrink: 0;
		color: var(--cds-icon-secondary);
	}

	.end {
		display: flex;
		flex-shrink: 0;
		align-items: center;
		gap: var(--cds-spacing-03);
		margin-inline-start: auto;
	}

	.end :global(.total) {
		white-space: nowrap;
		font-variant-numeric: tabular-nums;
	}

	.empty {
		padding: var(--cds-spacing-04) var(--cds-spacing-05);
		border: 1px dashed var(--cds-border-subtle);
		color: var(--cds-text-secondary);
		font-size: var(--cds-body-compact-01-font-size);
	}
</style>
