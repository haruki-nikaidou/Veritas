<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { accountLabel, exponentOf, type AccountView, type CurrencyView, type InvestmentView } from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { payoutAccounts, payoutPrincipal } from '#lib/investments.js';
	import { decimalOf, formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Record the payout `investment` has due: its interest as income, then
	 * principal and interest moved to the payout account. Posts to the
	 * page's `recordPayout` action (`recordPayoutAction`).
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
	action="?/recordPayout"
	{label}
	title={m.investment_record_payout_title({ name: accountLabel(investment) })}
	description={m.investment_record_payout_description({
		principal: formatAmount(payoutPrincipal(investment), investment.currency, exponent)
	})}
	submit={m.recurring_record()}
	fields={{ id: investment.accountId, payout_on: investment.payoutOn ?? '', currency: investment.currency }}
	bind:open
>
	<Field.Field>
		<Field.FieldLabel for="payout-interest">{m.investment_interest()} ({investment.currency})</Field.FieldLabel>
		<Input
			id="payout-interest"
			name="interest"
			value={investment.payoutInterest === null ? '' : decimalOf(investment.payoutInterest, exponent)}
			inputmode="decimal"
			required
			autocomplete="off"
		/>
		<Field.FieldDescription>{m.investment_interest_hint()}</Field.FieldDescription>
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="payout-date">{m.tx_date()}</Field.FieldLabel>
		<DatePicker id="payout-date" name="occurred_on" value={occurredOn} required />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="payout-account">{m.investment_payout_account()}</Field.FieldLabel>
		<FormSelect
			id="payout-account"
			name="payout_account"
			items={targets.map((a) => ({ value: a.id, label: accountLabel(a) }))}
			bind:value={payoutAccountId}
			required
			class="w-full"
		/>
	</Field.Field>
</FormDialog>
