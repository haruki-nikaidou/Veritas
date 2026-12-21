<script lang="ts">
	import { ContentSwitcher, Switch, TextArea, TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import {
		accountLabel,
		categoryItems,
		exponentOf,
		type AccountView,
		type CategoryView,
		type CurrencyView,
		type TransactionKind,
		type TransactionView
	} from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { createTransaction, updateTransaction } from '#lib/transactions.remote.js';

	/** Add a transaction, or edit `transaction`. */
	let {
		accounts,
		categories,
		currencies,
		transaction = null,
		label,
		open = $bindable(false)
	}: {
		/** The accounts the member may book on. */
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
		transaction?: TransactionView | null;
		label?: string | undefined;
		open?: boolean;
	} = $props();

	const KINDS: TransactionKind[] = ['expense', 'income', 'transfer'];

	const update = $derived(transaction === null ? null : updateTransaction.for(transaction.id));
	const save: FormInstance<object> = $derived(update ?? createTransaction);
	const fields = $derived((update ?? createTransaction).fields);

	// Each opening starts from `transaction` (or a blank one).
	let kind = $state<TransactionKind>('expense');
	let accountId = $state('');
	let targetId = $state('');
	let categoryId = $state('');
	let isPublic = $state(false);

	$effect(() => {
		if (!open) return;
		kind = transaction?.kind ?? 'expense';
		accountId = transaction?.accountId ?? usable[0]?.id ?? '';
		targetId = transaction?.transferAccountId ?? '';
		categoryId = transaction?.categoryId ?? '';
		isPublic = transaction?.public ?? false;
	});

	/** Accounts in use, and the transaction's own even when archived. */
	const usable = $derived(
		accounts.filter((a) => !a.archived || a.id === transaction?.accountId || a.id === transaction?.transferAccountId)
	);
	const account = $derived(usable.find((a) => a.id === accountId));
	const targets = $derived(usable.filter((a) => a.ownerId === account?.ownerId && a.id !== accountId));
	const target = $derived(targets.find((a) => a.id === targetId));
	const accountItems = $derived(
		usable.map((a) => ({ value: a.id, label: a.ownerId === account?.ownerId || !a.ownerName ? `${accountLabel(a)} (${a.currency})` : `${a.ownerName} · ${accountLabel(a)} (${a.currency})` }))
	);
	const categoryOptions = $derived(
		kind === 'transfer' ? [] : [{ value: '', label: m.tx_uncategorized() }, ...categoryItems(categories, kind)]
	);

	const amount = $derived(
		transaction === null ? '' : decimalOf(transaction.amount, exponentOf(currencies, transaction.currency))
	);
	const transferAmount = $derived(
		transaction?.transferAmount == null || transaction.transferCurrency === null
			? ''
			: decimalOf(transaction.transferAmount, exponentOf(currencies, transaction.transferCurrency))
	);
</script>

<FormDialog
	form={save}
	{label}
	kind="primary"
	title={transaction === null ? m.tx_add() : m.tx_edit()}
	submit={m.save()}
	success={() => (transaction === null ? m.done_transaction_created() : m.done_transaction_updated())}
	bind:open
>
	<input {...fields.kind.as('hidden', kind)} />
	<ContentSwitcher
		bind:selectedIndex={
			() => KINDS.indexOf(kind),
			(index) => {
				if (KINDS[index] === kind) return;
				kind = KINDS[index] ?? 'expense';
				categoryId = '';
			}
		}
	>
		<Switch text={m.kind_expense()} />
		<Switch text={m.kind_income()} />
		<Switch text={m.kind_transfer()} />
	</ContentSwitcher>
	<FormCombobox
		id="tx-account"
		name={fields.account.as('text').name}
		label={kind === 'transfer' ? m.tx_from_account() : m.tx_account()}
		items={accountItems}
		bind:value={accountId}
		required
	/>
	<FieldGrid>
		<TextInput
			id="tx-amount"
			{...fields.amount.as('text', amount)}
			labelText="{m.tx_amount()}{account ? ` (${account.currency})` : ''}"
			inputmode="decimal"
			required
			autocomplete="off"
		/>
		<DatePicker
			id="tx-date"
			name={fields.occurred_on.as('text').name}
			label={m.tx_date()}
			value={transaction?.occurredOn ?? localToday()}
			required
		/>
	</FieldGrid>
	{#if kind === 'transfer'}
		<FormCombobox
			id="tx-target"
			name={fields.transfer_account.as('text').name}
			label={m.tx_to_account()}
			items={targets.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))}
			bind:value={targetId}
			required
		/>
		{#if target !== undefined && account !== undefined && target.currency !== account.currency}
			<TextInput
				id="tx-received"
				{...fields.transfer_amount.as('text', transferAmount)}
				labelText="{m.tx_received()} ({target.currency})"
				inputmode="decimal"
				required
				autocomplete="off"
			/>
		{/if}
	{:else}
		<FormSelect
			id="tx-category"
			name={fields.category.as('text').name}
			label={m.tx_category()}
			items={categoryOptions}
			bind:value={categoryId}
		/>
	{/if}
	<TextInput
		id="tx-payee"
		{...fields.payee.as('text', transaction?.payee ?? '')}
		labelText={m.tx_payee()}
		maxlength={128}
		autocomplete="off"
	/>
	<TextArea
		id="tx-note"
		{...fields.note.as('text', transaction?.note ?? '')}
		labelText={m.tx_note()}
		maxlength={2000}
		rows={2}
	/>
	{#if kind !== 'transfer'}
		<SwitchField
			id="tx-public"
			name={fields.public.as('checkbox').name}
			label={m.tx_public()}
			description={m.tx_public_hint()}
			checked={isPublic}
			onchange={(next) => (isPublic = next)}
		/>
	{/if}
</FormDialog>
