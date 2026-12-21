<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import { accountLabel, exponentOf, type AccountView, type CurrencyView, type InvestmentView } from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { payoutAccounts, payoutPrincipal } from '#lib/investments.js';
	import { recordPayout } from '#lib/investments.remote.js';
	import { decimalOf, formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Record the payout `investment` has due: its interest as income, then
	 * principal and interest moved to the payout account.
	 */
	let {
		investment,
		accounts,
		currencies,
		label,
		open = $bindable(false)
	}: {
		investment: InvestmentView;
		/** The accounts the payout may go to are picked from these. */
		accounts: AccountView[];
		currencies: CurrencyView[];
		label?: string | undefined;
		open?: boolean;
	} = $props();

	const record = $derived(recordPayout.for(investment.accountId));
	const exponent = $derived(exponentOf(currencies, investment.currency));
	const targets = $derived(
		payoutAccounts(accounts, {
			ownerId: investment.ownerId,
			currency: investment.currency,
			accountId: investment.accountId,
			keep: investment.payoutAccountId
		})
	);
	let payoutAccountId = $derived(investment.payoutAccountId ?? '');
	const today = localToday();
	/** A payout recorded early happens today; a late one happened when it was due. */
	const occurredOn = $derived(investment.payoutOn !== null && investment.payoutOn <= today ? investment.payoutOn : today);
</script>

<FormDialog
	form={record}
	{label}
	title={m.investment_record_payout_title({ name: accountLabel(investment) })}
	description={m.investment_record_payout_description({
		principal: formatAmount(payoutPrincipal(investment), investment.currency, exponent)
	})}
	submit={m.recurring_record()}
	success={() => m.done_payout_recorded()}
	bind:open
>
	<input {...record.fields.payout_on.as('hidden', investment.payoutOn ?? '')} />
	<input {...record.fields.currency.as('hidden', investment.currency)} />
	<TextInput
		id="payout-interest"
		{...record.fields.interest.as(
			'text',
			investment.payoutInterest === null ? '' : decimalOf(investment.payoutInterest, exponent)
		)}
		labelText="{m.investment_interest()} ({investment.currency})"
		helperText={m.investment_interest_hint()}
		inputmode="decimal"
		required
		autocomplete="off"
	/>
	<DatePicker
		id="payout-date"
		name={record.fields.occurred_on.as('text').name}
		label={m.tx_date()}
		value={occurredOn}
		required
	/>
	<FormCombobox
		id="payout-account"
		name={record.fields.payout_account.as('text').name}
		label={m.investment_payout_account()}
		items={targets.map((a) => ({ value: a.id, label: accountLabel(a) }))}
		bind:value={payoutAccountId}
		required
	/>
</FormDialog>
