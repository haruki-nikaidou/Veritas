<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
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
	variant="default"
	title={transaction === null ? m.tx_add() : m.tx_edit()}
	submit={m.save()}
	success={() => (transaction === null ? m.done_transaction_created() : m.done_transaction_updated())}
	bind:open
>
	<input {...fields.kind.as('hidden', kind)} />
	<Tabs.Root
		bind:value={
			() => kind,
			(next) => {
				kind = next as TransactionKind;
				categoryId = '';
			}
		}
	>
		<Tabs.List class="w-full">
			<Tabs.Trigger value="expense">{m.kind_expense()}</Tabs.Trigger>
			<Tabs.Trigger value="income">{m.kind_income()}</Tabs.Trigger>
			<Tabs.Trigger value="transfer">{m.kind_transfer()}</Tabs.Trigger>
		</Tabs.List>
	</Tabs.Root>
	<Field.Field>
		<Field.FieldLabel for="tx-account">{kind === 'transfer' ? m.tx_from_account() : m.tx_account()}</Field.FieldLabel>
		<FormCombobox id="tx-account" name={fields.account.as('text').name} items={accountItems} bind:value={accountId} required />
	</Field.Field>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.FieldLabel for="tx-amount">{m.tx_amount()}{account ? ` (${account.currency})` : ''}</Field.FieldLabel>
			<Input id="tx-amount" {...fields.amount.as('text', amount)} inputmode="decimal" required autocomplete="off" />
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="tx-date">{m.tx_date()}</Field.FieldLabel>
			<DatePicker id="tx-date" name={fields.occurred_on.as('text').name} value={transaction?.occurredOn ?? localToday()} required />
		</Field.Field>
	</div>
	{#if kind === 'transfer'}
		<Field.Field>
			<Field.FieldLabel for="tx-target">{m.tx_to_account()}</Field.FieldLabel>
			<FormCombobox
				id="tx-target"
				name={fields.transfer_account.as('text').name}
				items={targets.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))}
				bind:value={targetId}
				required
			/>
		</Field.Field>
		{#if target !== undefined && account !== undefined && target.currency !== account.currency}
			<Field.Field>
				<Field.FieldLabel for="tx-received">{m.tx_received()} ({target.currency})</Field.FieldLabel>
				<Input id="tx-received" {...fields.transfer_amount.as('text', transferAmount)} inputmode="decimal" required autocomplete="off" />
			</Field.Field>
		{/if}
	{:else}
		<Field.Field>
			<Field.FieldLabel for="tx-category">{m.tx_category()}</Field.FieldLabel>
			<FormSelect id="tx-category" name={fields.category.as('text').name} items={categoryOptions} bind:value={categoryId} class="w-full" />
		</Field.Field>
	{/if}
	<Field.Field>
		<Field.FieldLabel for="tx-payee">{m.tx_payee()}</Field.FieldLabel>
		<Input id="tx-payee" {...fields.payee.as('text', transaction?.payee ?? '')} maxlength={128} autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="tx-note">{m.tx_note()}</Field.FieldLabel>
		<Textarea id="tx-note" {...fields.note.as('text', transaction?.note ?? '')} maxlength={2000} rows={2} />
	</Field.Field>
	{#if kind !== 'transfer'}
		<Field.Field orientation="horizontal">
			<Field.FieldContent>
				<Field.FieldLabel for="tx-public">{m.tx_public()}</Field.FieldLabel>
				<Field.FieldDescription>{m.tx_public_hint()}</Field.FieldDescription>
			</Field.FieldContent>
			<Switch id="tx-public" name={fields.public.as('checkbox').name} bind:checked={isPublic} />
		</Field.Field>
	{/if}
</FormDialog>
