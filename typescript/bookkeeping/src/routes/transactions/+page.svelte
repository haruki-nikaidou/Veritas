<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { Button, Text } from 'carbon-components-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import Pager from '#lib/components/pager.svelte';
	import ShareDialog from '#lib/components/share-dialog.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { accountLabel, type TransactionView } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';
	import { deleteTransaction, transactionList } from '#lib/transactions.remote.js';
	import type { PageProps } from './$types';

	let { data: layout }: PageProps = $props();

	const data = $derived({ ...layout, ...(await transactionList({ all: layout.all, search: page.url.search })) });

	let selected = $state<TransactionView | null>(null);
	let editOpen = $state(false);
	let deleteOpen = $state(false);
	let shareOpen = $state(false);

	const owners = $derived([...new Map(data.accounts.map((a) => [a.ownerId, a.ownerName])).entries()]);
	const accountName = (id: string) => {
		const account = data.accounts.find((a) => a.id === id);
		return account && accountLabel(account);
	};
	const categoryOptions = $derived([
		{ value: '', label: m.tx_filter_any_category() },
		...data.categories
			.filter((c) => c.parentId === null)
			.flatMap((parent) => [
				{ value: parent.id, label: parent.name },
				...data.categories
					.filter((c) => c.parentId === parent.id)
					.map((c) => ({ value: c.id, label: `${parent.name} / ${c.name}` }))
			])
	]);

	// The filter form's values follow the page's query.
	let owner = $derived(data.filter.owner);
	let account = $derived(data.filter.account);
	let category = $derived(data.filter.category);
	let kind = $derived<string>(data.filter.kind);
	let publicOnly = $derived(data.filter.public);
</script>

<PageTitle parts={[m.nav_transactions()]} />

<Page>
	<div class="title">
		<Text tag="h1" type="heading-05">{m.nav_transactions()}</Text>
		<TransactionDialog
			label={m.tx_add()}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
			memberId={data.memberId}
		/>
	</div>

	<form method="GET" class="filter">
		{#if data.all}
			<div class="field narrow">
				<FormSelect
					id="filter-owner"
					name="owner"
					label={m.tx_filter_owner()}
					items={[{ value: '', label: m.tx_filter_anyone() }, ...owners.map(([id, name]) => ({ value: id, label: name || id }))]}
					bind:value={owner}
				/>
			</div>
		{/if}
		<div class="field">
			<FormCombobox
				id="filter-account"
				name="account"
				label={m.tx_account()}
				items={[{ value: '', label: m.tx_filter_any_account() }, ...data.accounts.map((a) => ({ value: a.id, label: accountLabel(a) }))]}
				bind:value={account}
			/>
		</div>
		<div class="field">
			<FormSelect id="filter-category" name="category" label={m.tx_category()} items={categoryOptions} bind:value={category} />
		</div>
		<div class="field narrow">
			<FormSelect
				id="filter-kind"
				name="kind"
				label={m.tx_kind()}
				items={[
					{ value: '', label: m.tx_filter_any_kind() },
					{ value: 'expense', label: m.kind_expense() },
					{ value: 'income', label: m.kind_income() },
					{ value: 'transfer', label: m.kind_transfer() }
				]}
				bind:value={kind}
			/>
		</div>
		<div class="field">
			<DatePicker id="filter-from" name="from" label={m.tx_from()} value={data.filter.from} />
		</div>
		<div class="field">
			<DatePicker id="filter-to" name="to" label={m.tx_to()} value={data.filter.to} />
		</div>
		<div class="toggle">
			<SwitchField
				id="filter-public"
				label={m.tx_filter_public()}
				checked={publicOnly}
				onchange={(next) => (publicOnly = next)}
			/>
			{#if publicOnly}<input type="hidden" name="public" value="1" />{/if}
		</div>
		<div class="buttons">
			<Button type="submit" kind="secondary" size="field">{m.tx_filter_apply()}</Button>
			<Button href={resolve('/transactions')} kind="ghost" size="field">{m.tx_filter_clear()}</Button>
		</div>
	</form>

	<TransactionTable
		transactions={data.transactions}
		{accountName}
		categories={data.categories}
		currencies={data.currencies}
		onedit={(tx) => {
			selected = tx;
			editOpen = true;
		}}
		ondelete={(tx) => {
			selected = tx;
			deleteOpen = true;
		}}
		onshare={(tx) => {
			selected = tx;
			shareOpen = true;
		}}
	/>
	<Pager next={data.next} />
</Page>

{#if selected !== null}
	{#key selected.id}
		<TransactionDialog
			transaction={selected}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
			memberId={data.memberId}
			bind:open={editOpen}
		/>
		<ShareDialog target={{ transactionId: selected.id }} bind:open={shareOpen} />
	{/key}
	<ConfirmForm
		form={deleteTransaction.for(selected.id)}
		title={m.tx_delete_title()}
		description={m.tx_delete_description()}
		confirm={m.delete()}
		success={() => m.done_transaction_deleted()}
		bind:open={deleteOpen}
	/>
{/if}

<style>
	.title {
		display: flex;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.filter {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-05) var(--cds-spacing-04);
	}

	.field {
		inline-size: 12rem;
	}

	.field.narrow {
		inline-size: 9rem;
	}

	.buttons {
		display: flex;
		gap: var(--cds-spacing-03);
	}

	@media (max-width: 42rem) {
		.field,
		.field.narrow {
			inline-size: 100%;
		}
	}
</style>
