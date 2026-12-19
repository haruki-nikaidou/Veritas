<script lang="ts">
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import Pager from '#lib/components/pager.svelte';
	import ShareDialog from '#lib/components/share-dialog.svelte';
	import TransactionDialog from '#lib/components/transaction-dialog.svelte';
	import TransactionTable from '#lib/components/transaction-table.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex items-center justify-between gap-4">
			<h1 class="text-2xl font-semibold">{m.nav_transactions()}</h1>
			<TransactionDialog
				label={m.tx_add()}
				accounts={data.accounts}
				categories={data.categories}
				currencies={data.currencies}
			/>
		</div>

		<form method="GET" class="flex flex-wrap items-end gap-3">
			{#if data.all}
				<Field.Field class="w-40">
					<Field.FieldLabel for="filter-owner">{m.tx_filter_owner()}</Field.FieldLabel>
					<FormSelect
						id="filter-owner"
						name="owner"
						items={[{ value: '', label: m.tx_filter_anyone() }, ...owners.map(([id, name]) => ({ value: id, label: name || id }))]}
						bind:value={owner}
					/>
				</Field.Field>
			{/if}
			<Field.Field class="w-48">
				<Field.FieldLabel for="filter-account">{m.tx_account()}</Field.FieldLabel>
				<FormCombobox
					id="filter-account"
					name="account"
					items={[{ value: '', label: m.tx_filter_any_account() }, ...data.accounts.map((a) => ({ value: a.id, label: accountLabel(a) }))]}
					bind:value={account}
				/>
			</Field.Field>
			<Field.Field class="w-48">
				<Field.FieldLabel for="filter-category">{m.tx_category()}</Field.FieldLabel>
				<FormSelect id="filter-category" name="category" items={categoryOptions} bind:value={category} />
			</Field.Field>
			<Field.Field class="w-36">
				<Field.FieldLabel for="filter-kind">{m.tx_kind()}</Field.FieldLabel>
				<FormSelect
					id="filter-kind"
					name="kind"
					items={[
						{ value: '', label: m.tx_filter_any_kind() },
						{ value: 'expense', label: m.kind_expense() },
						{ value: 'income', label: m.kind_income() },
						{ value: 'transfer', label: m.kind_transfer() }
					]}
					bind:value={kind}
				/>
			</Field.Field>
			<Field.Field class="w-48">
				<Field.FieldLabel for="filter-from">{m.tx_from()}</Field.FieldLabel>
				<DatePicker id="filter-from" name="from" value={data.filter.from} />
			</Field.Field>
			<Field.Field class="w-48">
				<Field.FieldLabel for="filter-to">{m.tx_to()}</Field.FieldLabel>
				<DatePicker id="filter-to" name="to" value={data.filter.to} />
			</Field.Field>
			<Field.Field orientation="horizontal" class="w-auto">
				<Switch id="filter-public" bind:checked={publicOnly} />
				<Field.FieldLabel for="filter-public">{m.tx_filter_public()}</Field.FieldLabel>
				{#if publicOnly}<input type="hidden" name="public" value="1" />{/if}
			</Field.Field>
			<Button type="submit" variant="secondary">{m.tx_filter_apply()}</Button>
			<Button href={resolve('/transactions')} variant="ghost">{m.tx_filter_clear()}</Button>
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
	</div>
</div>

{#if selected !== null}
	{#key selected.id}
		<TransactionDialog
			transaction={selected}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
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
