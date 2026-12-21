<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import { accountLabel, categoryItems, type AccountView, type CategoryView, type InvestmentKind } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of an investment's terms, bound through `fields` of a remote
	 * form that reads them with `termsOf`: those of `kind`, which the form
	 * names itself. `payoutAccounts` are the accounts a payout may go to.
	 */
	let {
		fields,
		kind,
		payoutAccounts,
		categories,
		rate = $bindable(''),
		openedOn = $bindable(''),
		maturesOn = $bindable(''),
		payoutAccountId = $bindable(''),
		minHoldDays = 0,
		noticeDays = 0,
		categoryId: storedCategory = '',
		autoRecord: storedAuto = false
	}: {
		fields: {
			rate: RemoteFormField<string>;
			opened_on: RemoteFormField<string>;
			matures_on: RemoteFormField<string>;
			min_hold_days: RemoteFormField<string>;
			notice_days: RemoteFormField<string>;
			payout_account: RemoteFormField<string>;
			category: RemoteFormField<string>;
			auto_record: RemoteFormField<boolean>;
		};
		kind: InvestmentKind;
		payoutAccounts: AccountView[];
		categories: CategoryView[];
		rate?: string;
		openedOn?: string;
		maturesOn?: string;
		payoutAccountId?: string;
		minHoldDays?: number;
		noticeDays?: number;
		categoryId?: string;
		autoRecord?: boolean;
	} = $props();

	let categoryId = $derived(storedCategory);
	let autoRecord = $derived(storedAuto);
</script>

<FieldGrid>
	<TextInput
		id="inv-rate"
		name={fields.rate.as('text').name}
		bind:value={() => rate, (next) => (rate = String(next ?? ''))}
		labelText={m.investment_rate()}
		inputmode="decimal"
		required
		autocomplete="off"
	/>
	<DatePicker
		id="inv-opened"
		name={fields.opened_on.as('text').name}
		label={m.investment_opened_on()}
		bind:value={openedOn}
		required
	/>
	{#if kind === 'notice_deposit'}
		<TextInput
			id="inv-hold"
			name={fields.min_hold_days.as('text').name}
			labelText={m.investment_min_hold_days()}
			type="number"
			min={0}
			max={3660}
			value={String(minHoldDays)}
			required
		/>
		<TextInput
			id="inv-notice"
			name={fields.notice_days.as('text').name}
			labelText={m.investment_notice_days()}
			type="number"
			min={0}
			max={3660}
			value={String(noticeDays)}
			required
		/>
	{:else}
		<DatePicker
			id="inv-matures"
			name={fields.matures_on.as('text').name}
			label={m.investment_matures_on()}
			bind:value={maturesOn}
			min={openedOn}
			required
		/>
	{/if}
</FieldGrid>
<FormCombobox
	id="inv-payout"
	name={fields.payout_account.as('text').name}
	label={m.investment_payout_account()}
	helperText={m.investment_payout_account_hint()}
	items={[
		{ value: '', label: m.institution_none() },
		...payoutAccounts.map((a) => ({ value: a.id, label: accountLabel(a) }))
	]}
	bind:value={payoutAccountId}
/>
<FormSelect
	id="inv-category"
	name={fields.category.as('text').name}
	label={m.investment_category()}
	items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(categories, 'income')]}
	bind:value={categoryId}
/>
{#if kind !== 'notice_deposit'}
	<SwitchField
		id="inv-auto"
		name={fields.auto_record.as('checkbox').name}
		label={m.investment_auto()}
		description={m.investment_auto_hint()}
		checked={autoRecord && payoutAccountId !== ''}
		onchange={(next) => (autoRecord = next)}
		disabled={payoutAccountId === ''}
	/>
{/if}
