<script lang="ts">
	import { untrack } from 'svelte';
	import { Button, Text, TextArea, TextInput } from 'carbon-components-svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import {
		accountLabel,
		categoryItems,
		exponentOf,
		INTERVAL_UNITS,
		type IntervalUnit,
		type Platform,
		type RecurringKind
	} from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { paymentsPath } from '#lib/paths.js';
	import { keepValues } from '#lib/remote-form.js';
	import { createPayment, paymentEditor, updatePayment } from '#lib/scheduled.remote.js';

	/**
	 * The page that adds a bill or a subscription (`kind`), or with `id`
	 * edits that payment, which is of that kind, of the books the layout's
	 * `data` shows. A saved form goes back to the list; a refused one stays,
	 * with why. The page makes it anew for another payment.
	 */
	let {
		kind,
		data,
		id,
		hideInvestment = false
	}: {
		kind: RecurringKind;
		data: { all: boolean; platforms: Platform[] };
		id?: string | undefined;
		/** Leave the investment accounts out of the accounts to pay from, but the payment's own. */
		hideInvestment?: boolean;
	} = $props();

	const editor = $derived(await paymentEditor({ all: data.all, kind, id }));
	// An instance of the page's own, which goes with it, and its refusal too.
	const update = $derived(id === undefined ? null : updatePayment.for(id));
	const save = $derived(update ?? createPayment.for(kind));
	const fields = $derived(save.fields);

	// The form starts from the payment, and is the member's from then on.
	const payment = untrack(() => editor.payment);
	const usable = $derived(editor.accounts.filter((a) => !a.archived || a.id === payment?.accountId));
	const payable = $derived(
		hideInvestment ? usable.filter((a) => a.kind !== 'investment' || a.id === payment?.accountId) : usable
	);

	let platform = $state(payment?.platform ?? '');
	let name = $state(payment?.name ?? '');
	let accountId = $state(payment?.accountId ?? '');
	let varies = $state(payment !== null && payment.amount === null);
	let targetId = $state(payment?.transferAccountId ?? '');
	let categoryId = $state(payment?.categoryId ?? '');
	let isPublic = $state(payment?.public ?? false);
	let autoRecord = $state(payment?.autoRecord ?? false);
	let unit = $state<IntervalUnit>(payment?.intervalUnit ?? 'month');

	const account = $derived(usable.find((a) => a.id === accountId));
	const targets = $derived(
		usable.filter((a) => a.ownerId === account?.ownerId && a.currency === account?.currency && a.id !== accountId)
	);
	const transfer = $derived(targetId !== '' && targets.some((a) => a.id === targetId));
	const amount = $derived(
		payment?.amount == null ? '' : decimalOf(payment.amount, exponentOf(editor.currencies, payment.currency))
	);
	const title = $derived(
		kind === 'bill'
			? payment === null
				? m.recurring_add_bill()
				: m.recurring_edit_bill()
			: payment === null
				? m.recurring_add_subscription()
				: m.recurring_edit_subscription()
	);

	const UNIT_LABELS: Record<IntervalUnit, () => string> = {
		day: m.unit_days,
		week: m.unit_weeks,
		month: m.unit_months,
		year: m.unit_years
	};
</script>

<PageTitle parts={[title, m.nav_scheduled()]} />

<Page size="sm">
	<Text tag="h1" type="heading-05">{title}</Text>
	<form {...save.enhance(keepValues)} class="form">
		<FormAlert issues={save.fields.allIssues()} />
		{#if update !== null}
			<input {...update.fields.kind.as('hidden', kind)} />
		{/if}
		{#if kind === 'subscription'}
			<FormSelect
				id="rp-platform"
				name={fields.platform.as('text').name}
				label={m.recurring_platform()}
				items={[
					...data.platforms.map((p) => ({ value: p.key, label: p.name })),
					{ value: '', label: m.recurring_platform_other() }
				]}
				bind:value={
					() => platform,
					(next) => {
						const before = data.platforms.find((p) => p.key === platform)?.name ?? '';
						platform = next ?? '';
						if (name === '' || name === before) name = data.platforms.find((p) => p.key === next)?.name ?? '';
					}
				}
			/>
		{/if}
		<TextInput
			id="rp-name"
			name={fields.name.as('text').name}
			bind:value={() => name, (next) => (name = String(next ?? ''))}
			labelText={m.recurring_name()}
			required
			maxlength={64}
			autocomplete="off"
		/>
		<FormCombobox
			id="rp-account"
			name={fields.account.as('text').name}
			label={m.recurring_account()}
			items={payable.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))}
			bind:value={accountId}
			required
		/>
		<SwitchField
			id="rp-varies"
			name={fields.varies.as('checkbox').name}
			label={m.recurring_varies()}
			checked={varies}
			onchange={(next) => {
				varies = next;
				if (next) autoRecord = false;
			}}
		/>
		{#if !varies}
			<TextInput
				id="rp-amount"
				name={fields.amount.as('text').name}
				value={amount}
				labelText="{m.tx_amount()}{account ? ` (${account.currency})` : ''}"
				inputmode="decimal"
				required
				autocomplete="off"
			/>
		{/if}
		<FormCombobox
			id="rp-target"
			name={fields.transfer_account.as('text').name}
			label={m.recurring_pays_off()}
			items={[
				{ value: '', label: m.recurring_pays_off_none() },
				...targets.map((a) => ({ value: a.id, label: accountLabel(a) }))
			]}
			bind:value={targetId}
		/>
		{#if !transfer}
			<FormSelect
				id="rp-category"
				name={fields.category.as('text').name}
				label={m.tx_category()}
				items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(editor.categories, 'expense')]}
				bind:value={categoryId}
			/>
			<SwitchField
				id="rp-public"
				name={fields.public.as('checkbox').name}
				label={m.tx_public()}
				description={m.recurring_public_hint()}
				checked={isPublic}
				onchange={(next) => (isPublic = next)}
			/>
		{/if}
		<SwitchField
			id="rp-auto"
			name={fields.auto_record.as('checkbox').name}
			label={m.recurring_auto()}
			description={m.recurring_auto_hint()}
			checked={autoRecord && !varies}
			onchange={(next) => (autoRecord = next)}
			disabled={varies}
		/>
		<FieldGrid>
			<TextInput
				id="rp-count"
				name={fields.interval_count.as('text').name}
				labelText={m.recurring_every()}
				type="number"
				min={1}
				max={366}
				value={String(payment?.intervalCount ?? 1)}
				required
			/>
			<FormSelect
				id="rp-unit"
				name={fields.interval_unit.as('text').name}
				label={m.recurring_unit()}
				items={INTERVAL_UNITS.map((u) => ({ value: u, label: UNIT_LABELS[u]() }))}
				bind:value={unit}
			/>
			<DatePicker
				id="rp-next"
				name={fields.next_due_on.as('text').name}
				label={m.recurring_next_due()}
				value={payment === null ? localToday() : (payment.nextDueOn ?? '')}
				required={payment === null}
			/>
			<DatePicker id="rp-end" name={fields.end_on.as('text').name} label={m.recurring_end()} value={payment?.endOn ?? ''} />
		</FieldGrid>
		<TextArea
			id="rp-note"
			name={fields.note.as('text').name}
			value={payment?.note ?? ''}
			labelText={m.tx_note()}
			maxlength={2000}
			rows={2}
		/>
		<div class="buttons">
			<Button href={paymentsPath(kind)} kind="ghost">{m.dialog_cancel()}</Button>
			<Button type="submit">{m.save()}</Button>
		</div>
	</form>
</Page>

<style>
	.form {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.buttons {
		display: flex;
		justify-content: flex-end;
		gap: var(--cds-spacing-03);
	}
</style>
