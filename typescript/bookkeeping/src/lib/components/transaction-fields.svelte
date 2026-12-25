<script lang="ts">
	import { untrack } from 'svelte';
	import type { RemoteFormField } from '$app/server';
	import { ContentSwitcher, Switch, TextArea, TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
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

	/**
	 * The fields of a transaction, bound through `fields` of its remote form
	 * (`transactionInputOf` reads them): a new one's, or those of
	 * `transaction`. What they start from is read once, when they mount: a
	 * save reloads the books while its dialog is still open, and that must
	 * not touch what the member entered.
	 */
	let {
		fields,
		accounts,
		categories,
		currencies,
		transaction,
		memberId,
		hideInvestment
	}: {
		fields: Record<
			| 'kind'
			| 'account'
			| 'transfer_account'
			| 'amount'
			| 'transfer_amount'
			| 'category'
			| 'occurred_on'
			| 'payee'
			| 'note',
			RemoteFormField<string>
		> & { public: RemoteFormField<boolean> };
		/** The accounts the member may book on. */
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
		transaction: TransactionView | null;
		/** The signed-in member, whose own accounts are listed without an owner's name. */
		memberId: string;
		/** Leave the investment accounts out of an expense's accounts, but the transaction's own. */
		hideInvestment: boolean;
	} = $props();

	const KINDS: TransactionKind[] = ['expense', 'income', 'transfer'];

	/** Accounts in use, and the transaction's own even when archived. */
	const usable = $derived(
		accounts.filter((a) => !a.archived || a.id === transaction?.accountId || a.id === transaction?.transferAccountId)
	);

	const stored = untrack(() => transaction);
	let kind = $state<TransactionKind>(stored?.kind ?? 'expense');
	// A new transaction starts on no account: the member chooses it, so none is booked on unnoticed.
	let accountId = $state(stored?.accountId ?? '');
	let targetId = $state(stored?.transferAccountId ?? '');
	let categoryId = $state(stored?.categoryId ?? '');
	let isPublic = $state(stored?.public ?? false);

	const account = $derived(usable.find((a) => a.id === accountId));
	const targets = $derived(usable.filter((a) => a.ownerId === account?.ownerId && a.id !== accountId));
	const target = $derived(targets.find((a) => a.id === targetId));
	/** What the Account field offers: an expense goes without the investment accounts where they are hidden. */
	const offered = $derived(
		hideInvestment && kind === 'expense'
			? usable.filter((a) => a.kind !== 'investment' || a.id === transaction?.accountId)
			: usable
	);
	/**
	 * An account is listed under its owner's name unless it is the member's
	 * own. The label must not follow the chosen account: the field holds the
	 * label it was chosen by.
	 */
	const accountItems = $derived(
		offered.map((a) => ({
			value: a.id,
			label:
				a.ownerId === memberId || !a.ownerName
					? `${accountLabel(a)} (${a.currency})`
					: `${a.ownerName} · ${accountLabel(a)} (${a.currency})`
		}))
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

<input {...fields.kind.as('hidden', kind)} />
<ContentSwitcher
	bind:selectedIndex={
		() => KINDS.indexOf(kind),
		(index) => {
			if (KINDS[index] === kind) return;
			kind = KINDS[index] ?? 'expense';
			categoryId = '';
			// An account the new kind doesn't offer is no longer chosen.
			if (!offered.some((a) => a.id === accountId)) accountId = '';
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
