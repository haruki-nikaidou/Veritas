<script lang="ts">
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import { accountLabel, categoryItems, type AccountView, type CategoryView, type InvestmentKind } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of an investment's terms, for a form whose action reads them
	 * with `termsOf`: those of `kind`, which the form names itself.
	 * `payoutAccounts` are the accounts a payout may go to.
	 */
	let {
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

<div class="grid grid-cols-2 gap-4">
	<Field.Field>
		<Field.FieldLabel for="inv-rate">{m.investment_rate()}</Field.FieldLabel>
		<Input id="inv-rate" name="rate" bind:value={rate} inputmode="decimal" required autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="inv-opened">{m.investment_opened_on()}</Field.FieldLabel>
		<DatePicker id="inv-opened" name="opened_on" bind:value={openedOn} required />
	</Field.Field>
	{#if kind === 'notice_deposit'}
		<Field.Field>
			<Field.FieldLabel for="inv-hold">{m.investment_min_hold_days()}</Field.FieldLabel>
			<Input id="inv-hold" name="min_hold_days" type="number" min={0} max={3660} value={String(minHoldDays)} required />
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="inv-notice">{m.investment_notice_days()}</Field.FieldLabel>
			<Input id="inv-notice" name="notice_days" type="number" min={0} max={3660} value={String(noticeDays)} required />
		</Field.Field>
	{:else}
		<Field.Field>
			<Field.FieldLabel for="inv-matures">{m.investment_matures_on()}</Field.FieldLabel>
			<DatePicker id="inv-matures" name="matures_on" bind:value={maturesOn} min={openedOn} required />
		</Field.Field>
	{/if}
</div>
<Field.Field>
	<Field.FieldLabel for="inv-payout">{m.investment_payout_account()}</Field.FieldLabel>
	<FormSelect
		id="inv-payout"
		name="payout_account"
		items={[
			{ value: '', label: m.institution_none() },
			...payoutAccounts.map((a) => ({ value: a.id, label: accountLabel(a) }))
		]}
		bind:value={payoutAccountId}
		class="w-full"
	/>
	<Field.FieldDescription>{m.investment_payout_account_hint()}</Field.FieldDescription>
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="inv-category">{m.investment_category()}</Field.FieldLabel>
	<FormSelect
		id="inv-category"
		name="category"
		items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(categories, 'income')]}
		bind:value={categoryId}
		class="w-full"
	/>
</Field.Field>
{#if kind !== 'notice_deposit'}
	<Field.Field orientation="horizontal">
		<Field.FieldContent>
			<Field.FieldLabel for="inv-auto">{m.investment_auto()}</Field.FieldLabel>
			<Field.FieldDescription>{m.investment_auto_hint()}</Field.FieldDescription>
		</Field.FieldContent>
		<Switch
			id="inv-auto"
			bind:checked={() => autoRecord && payoutAccountId !== '', (next) => (autoRecord = next)}
			disabled={payoutAccountId === ''}
		/>
		<input type="hidden" name="auto_record" value={String(autoRecord && payoutAccountId !== '')} />
	</Field.Field>
{/if}
