<script lang="ts">
	import { resolve } from '$app/paths';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import InvestmentTermsFields from '#lib/components/investment-terms-fields.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { accountLabel, exponentOf, INVESTMENT_KINDS, type InvestmentKind } from '#lib/books.js';
	import { daysBetween } from '#lib/days.js';
	import { localToday } from '#lib/done.js';
	import { estimateInterest } from '#lib/investments.js';
	import { createInvestment, investmentChoices } from '#lib/investments.remote.js';
	import { investmentKindLabel } from '#lib/labels.js';
	import { formatAmount, parseAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';

	const data = $derived(await investmentChoices());
	// An instance of the page's own, which goes with it, and its refusal too.
	const create = createInvestment.for('new');
	const { fields } = create;

	let kind = $state<InvestmentKind>('term_deposit');
	let fundingId = $state('');
	let institutionId = $state('');
	let ownCurrency = $state('');
	let payoutAccountId = $state('');
	let principal = $state('');
	let rate = $state('');
	let openedOn = $state(localToday());
	let maturesOn = $state('');
	// The institution and the payout account follow the funding account until the member chooses them.
	let institutionChosen = false;
	let payoutChosen = false;

	const funding = $derived(data.accounts.find((a) => a.id === fundingId));
	/** The funding account's currency; without one, the chosen one, the base to begin with. */
	const chosenCurrency = $derived(ownCurrency || (data.currencies.find((c) => c.isBase)?.code ?? ''));
	const currency = $derived(funding?.currency ?? chosenCurrency);
	const exponent = $derived(exponentOf(data.currencies, currency));
	const payoutAccounts = $derived(data.accounts.filter((a) => a.currency === currency));

	/** A payout account of another currency is no longer one. */
	function keepPayout(code: string) {
		if (!data.accounts.some((a) => a.id === payoutAccountId && a.currency === code)) payoutAccountId = '';
	}

	function fund(id: string) {
		fundingId = id;
		const account = data.accounts.find((a) => a.id === id);
		if (!institutionChosen) institutionId = account?.institutionId ?? '';
		if (!payoutChosen) payoutAccountId = id;
		else keepPayout(account?.currency ?? chosenCurrency);
	}

	/** What the deposit earns by its maturity, when the form says enough to tell. */
	const estimate = $derived.by(() => {
		if (kind === 'notice_deposit' || rate.trim() === '') return null;
		const amount = parseAmount(principal, exponent);
		const percent = Number(rate);
		const days = daysBetween(openedOn, maturesOn);
		if (amount === null || !Number.isFinite(percent) || percent < 0 || days === null || days <= 0) return null;
		return { days, interest: estimateInterest(amount, percent, days) };
	});
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-2xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-col gap-1">
			<h1 class="text-2xl font-semibold">{m.investment_new_title()}</h1>
			<p class="text-sm text-muted-foreground">{m.investment_new_description()}</p>
		</div>
		<form {...create.enhance(keepValues)} class="flex flex-col gap-6">
			<FormAlert issues={fields.allIssues()} />
			<Field.FieldGroup>
				<Field.Field>
					<Field.FieldLabel for="new-kind">{m.account_kind()}</Field.FieldLabel>
					<FormSelect
						id="new-kind"
						name={fields.kind.as('text').name}
						items={INVESTMENT_KINDS.map((k) => ({ value: k, label: investmentKindLabel(k) }))}
						bind:value={kind}
						required
						class="w-full"
					/>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="new-name">{m.account_name()}</Field.FieldLabel>
					<Input id="new-name" {...fields.name.as('text')} required maxlength={64} autocomplete="off" />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="new-funding">{m.investment_funding()}</Field.FieldLabel>
					<FormCombobox
						id="new-funding"
						name={fields.funding_account.as('text').name}
						items={[
							{ value: '', label: m.investment_funding_none() },
							...data.accounts.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))
						]}
						bind:value={() => fundingId, fund}
					/>
					<Field.FieldDescription>
						{funding === undefined ? m.investment_funding_none_hint() : m.investment_funding_hint()}
					</Field.FieldDescription>
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="new-institution">{m.institution_label()}</Field.FieldLabel>
					<FormSelect
						id="new-institution"
						name={fields.institution.as('text').name}
						items={[
							{ value: '', label: m.institution_none() },
							...data.institutions.map((i) => ({ value: i.id, label: i.name }))
						]}
						bind:value={
							() => institutionId,
							(next) => {
								institutionId = next;
								institutionChosen = true;
							}
						}
						class="w-full"
					/>
				</Field.Field>
				<div class="grid grid-cols-2 gap-4">
					<Field.Field>
						<Field.FieldLabel for="new-principal">{m.investment_principal()}</Field.FieldLabel>
						<Input
							id="new-principal"
							name={fields.principal.as('text').name}
							bind:value={principal}
							inputmode="decimal"
							required
							autocomplete="off"
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="new-currency">{m.account_currency()}</Field.FieldLabel>
						<FormCombobox
							id="new-currency"
							name={fields.currency.as('text').name}
							items={data.currencies.map((c) => ({ value: c.code, label: c.code }))}
							bind:value={
								() => currency,
								(next) => {
									ownCurrency = next;
									keepPayout(next);
								}
							}
							disabled={funding !== undefined}
							required
						/>
					</Field.Field>
				</div>
				<InvestmentTermsFields
					{fields}
					{kind}
					{payoutAccounts}
					categories={data.categories}
					bind:rate
					bind:openedOn
					bind:maturesOn
					bind:payoutAccountId={
						() => payoutAccountId,
						(next) => {
							payoutAccountId = next;
							payoutChosen = true;
						}
					}
				/>
				<Field.Field>
					<Field.FieldLabel for="new-note">{m.tx_note()}</Field.FieldLabel>
					<Textarea id="new-note" {...fields.note.as('text')} maxlength={2000} rows={2} />
				</Field.Field>
			</Field.FieldGroup>
			{#if estimate !== null}
				<p class="rounded-md border border-dashed px-3 py-2.5 text-sm">
					{m.investment_estimate({ amount: formatAmount(estimate.interest, currency, exponent) })}
					<span class="block text-xs text-muted-foreground">{m.investment_estimate_hint({ days: estimate.days })}</span>
				</p>
			{/if}
			<div class="flex justify-end gap-2">
				<Button href={resolve('/accounts')} variant="ghost">{m.dialog_cancel()}</Button>
				<Button type="submit">{m.investment_create()}</Button>
			</div>
		</form>
	</div>
</div>
