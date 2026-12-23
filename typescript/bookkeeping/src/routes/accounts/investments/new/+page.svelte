<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, Text, TextArea, TextInput } from 'carbon-components-svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import InvestmentTermsFields from '#lib/components/investment-terms-fields.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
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

<PageTitle parts={[m.investment_new_title(), m.nav_accounts()]} />

<Page size="sm">
	<div class="title">
		<Text tag="h1" type="heading-05">{m.investment_new_title()}</Text>
		<Text type="body-compact-01" color="secondary">{m.investment_new_description()}</Text>
	</div>
	<form {...create.enhance(keepValues)} class="form">
		<FormAlert issues={fields.allIssues()} />
		<FormSelect
			id="new-kind"
			name={fields.kind.as('text').name}
			label={m.account_kind()}
			items={INVESTMENT_KINDS.map((k) => ({ value: k, label: investmentKindLabel(k) }))}
			bind:value={kind}
			required
		/>
		<TextInput
			id="new-name"
			{...fields.name.as('text')}
			labelText={m.account_name()}
			required
			maxlength={64}
			autocomplete="off"
		/>
		<FormCombobox
			id="new-funding"
			name={fields.funding_account.as('text').name}
			label={m.investment_funding()}
			helperText={funding === undefined ? m.investment_funding_none_hint() : m.investment_funding_hint()}
			items={[
				{ value: '', label: m.investment_funding_none() },
				...data.accounts.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))
			]}
			bind:value={() => fundingId, (next) => fund(next ?? '')}
		/>
		<FormSelect
			id="new-institution"
			name={fields.institution.as('text').name}
			label={m.institution_label()}
			items={[
				{ value: '', label: m.institution_none() },
				...data.institutions.map((i) => ({ value: i.id, label: i.name }))
			]}
			bind:value={
				() => institutionId,
				(next) => {
					institutionId = next ?? '';
					institutionChosen = true;
				}
			}
		/>
		<FieldGrid>
			<TextInput
				id="new-principal"
				name={fields.principal.as('text').name}
				bind:value={() => principal, (next) => (principal = String(next ?? ''))}
				labelText={m.investment_principal()}
				inputmode="decimal"
				required
				autocomplete="off"
			/>
			<FormCombobox
				id="new-currency"
				name={fields.currency.as('text').name}
				label={m.account_currency()}
				items={data.currencies.map((c) => ({ value: c.code, label: c.code }))}
				bind:value={
					() => currency,
					(next) => {
						ownCurrency = next ?? '';
						keepPayout(next ?? '');
					}
				}
				disabled={funding !== undefined}
				required
			/>
		</FieldGrid>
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
		<TextArea id="new-note" {...fields.note.as('text')} labelText={m.tx_note()} maxlength={2000} rows={2} />
		{#if estimate !== null}
			<div class="estimate">
				<Text type="body-compact-01">
					{m.investment_estimate({ amount: formatAmount(estimate.interest, currency, exponent) })}
				</Text>
				<Text type="helper-text-01" color="secondary">{m.investment_estimate_hint({ days: estimate.days })}</Text>
			</div>
		{/if}
		<div class="buttons">
			<Button href={resolve('/accounts')} kind="ghost">{m.dialog_cancel()}</Button>
			<Button type="submit">{m.investment_create()}</Button>
		</div>
	</form>
</Page>

<style>
	.title {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	.form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.estimate {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
		padding: var(--cds-spacing-04) var(--cds-spacing-05);
		border: 1px dashed var(--cds-border-subtle);
	}

	.buttons {
		display: flex;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
