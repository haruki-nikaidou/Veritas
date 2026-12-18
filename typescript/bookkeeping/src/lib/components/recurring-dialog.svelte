<script lang="ts">
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import {
		categoryItems,
		exponentOf,
		INTERVAL_UNITS,
		type AccountView,
		type CategoryView,
		type CurrencyView,
		type IntervalUnit,
		type Platform,
		type RecurringKind,
		type RecurringView
	} from '#lib/books.js';
	import { localToday } from '#lib/done.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Add a bill or subscription, or edit `payment`. Posts to `/recurring`. */
	let {
		accounts,
		categories,
		currencies,
		platforms,
		payment = null,
		label,
		open = $bindable(false)
	}: {
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
		platforms: Platform[];
		payment?: RecurringView | null;
		label?: string | undefined;
		open?: boolean;
	} = $props();

	let kind = $state<RecurringKind>('bill');
	let platform = $state('');
	let name = $state('');
	let accountId = $state('');
	let varies = $state(false);
	let targetId = $state('');
	let categoryId = $state('');
	let isPublic = $state(false);
	let autoRecord = $state(false);
	let unit = $state<IntervalUnit>('month');

	// Each opening starts from `payment` (or a blank one).
	$effect(() => {
		if (!open) return;
		kind = payment?.kind ?? 'bill';
		platform = payment?.platform ?? '';
		name = payment?.name ?? '';
		accountId = payment?.accountId ?? usable[0]?.id ?? '';
		varies = payment !== null && payment.amount === null;
		targetId = payment?.transferAccountId ?? '';
		categoryId = payment?.categoryId ?? '';
		isPublic = payment?.public ?? false;
		autoRecord = payment?.autoRecord ?? false;
		unit = payment?.intervalUnit ?? 'month';
	});

	const usable = $derived(accounts.filter((a) => !a.archived || a.id === payment?.accountId));
	const account = $derived(usable.find((a) => a.id === accountId));
	const targets = $derived(
		usable.filter((a) => a.ownerId === account?.ownerId && a.currency === account?.currency && a.id !== accountId)
	);
	const transfer = $derived(targetId !== '' && targets.some((a) => a.id === targetId));
	const amount = $derived(
		payment?.amount == null ? '' : decimalOf(payment.amount, exponentOf(currencies, payment.currency))
	);

	const UNIT_LABELS: Record<IntervalUnit, () => string> = {
		day: m.unit_days,
		week: m.unit_weeks,
		month: m.unit_months,
		year: m.unit_years
	};
</script>

<FormDialog
	action={payment === null ? '/recurring?/create' : '/recurring?/update'}
	{label}
	variant="default"
	title={payment === null ? m.recurring_add() : m.recurring_edit()}
	submit={m.save()}
	fields={payment === null ? {} : { id: payment.id }}
	bind:open
>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.FieldLabel for="rp-kind">{m.recurring_kind()}</Field.FieldLabel>
			<FormSelect
				id="rp-kind"
				name="kind"
				items={[
					{ value: 'bill', label: m.recurring_kind_bill() },
					{ value: 'subscription', label: m.recurring_kind_subscription() }
				]}
				bind:value={kind}
				class="w-full"
			/>
		</Field.Field>
		{#if kind === 'subscription'}
			<Field.Field>
				<Field.FieldLabel for="rp-platform">{m.recurring_platform()}</Field.FieldLabel>
				<FormSelect
					id="rp-platform"
					name="platform"
					items={[...platforms.map((p) => ({ value: p.key, label: p.name })), { value: '', label: m.recurring_platform_other() }]}
					bind:value={
						() => platform,
						(next) => {
							const before = platforms.find((p) => p.key === platform)?.name ?? '';
							platform = next;
							if (name === '' || name === before) name = platforms.find((p) => p.key === next)?.name ?? '';
						}
					}
					class="w-full"
				/>
			</Field.Field>
		{/if}
	</div>
	<Field.Field>
		<Field.FieldLabel for="rp-name">{m.recurring_name()}</Field.FieldLabel>
		<Input id="rp-name" name="name" bind:value={name} required maxlength={64} autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="rp-account">{m.recurring_account()}</Field.FieldLabel>
		<FormSelect
			id="rp-account"
			name="account"
			items={usable.map((a) => ({ value: a.id, label: `${a.name} (${a.currency})` }))}
			bind:value={accountId}
			required
			class="w-full"
		/>
	</Field.Field>
	<Field.Field orientation="horizontal">
		<Field.FieldLabel for="rp-varies">{m.recurring_varies()}</Field.FieldLabel>
		<Switch
			id="rp-varies"
			bind:checked={
				() => varies,
				(next) => {
					varies = next;
					if (next) autoRecord = false;
				}
			}
		/>
		<input type="hidden" name="varies" value={String(varies)} />
	</Field.Field>
	{#if !varies}
		<Field.Field>
			<Field.FieldLabel for="rp-amount">{m.tx_amount()}{account ? ` (${account.currency})` : ''}</Field.FieldLabel>
			<Input id="rp-amount" name="amount" value={amount} inputmode="decimal" required autocomplete="off" />
		</Field.Field>
	{/if}
	<Field.Field>
		<Field.FieldLabel for="rp-target">{m.recurring_pays_off()}</Field.FieldLabel>
		<FormSelect
			id="rp-target"
			name="transfer_account"
			items={[{ value: '', label: m.recurring_pays_off_none() }, ...targets.map((a) => ({ value: a.id, label: a.name }))]}
			bind:value={targetId}
			class="w-full"
		/>
	</Field.Field>
	{#if !transfer}
		<Field.Field>
			<Field.FieldLabel for="rp-category">{m.tx_category()}</Field.FieldLabel>
			<FormSelect
				id="rp-category"
				name="category"
				items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(categories, 'expense')]}
				bind:value={categoryId}
				class="w-full"
			/>
		</Field.Field>
		<Field.Field orientation="horizontal">
			<Field.FieldContent>
				<Field.FieldLabel for="rp-public">{m.tx_public()}</Field.FieldLabel>
				<Field.FieldDescription>{m.recurring_public_hint()}</Field.FieldDescription>
			</Field.FieldContent>
			<Switch id="rp-public" bind:checked={isPublic} />
			<input type="hidden" name="public" value={String(isPublic)} />
		</Field.Field>
	{/if}
	<Field.Field orientation="horizontal">
		<Field.FieldContent>
			<Field.FieldLabel for="rp-auto">{m.recurring_auto()}</Field.FieldLabel>
			<Field.FieldDescription>{m.recurring_auto_hint()}</Field.FieldDescription>
		</Field.FieldContent>
		<Switch id="rp-auto" bind:checked={autoRecord} disabled={varies} />
		<input type="hidden" name="auto_record" value={String(autoRecord && !varies)} />
	</Field.Field>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.FieldLabel for="rp-count">{m.recurring_every()}</Field.FieldLabel>
			<Input id="rp-count" name="interval_count" type="number" min={1} max={366} value={String(payment?.intervalCount ?? 1)} required />
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="rp-unit">{m.recurring_unit()}</Field.FieldLabel>
			<FormSelect
				id="rp-unit"
				name="interval_unit"
				items={INTERVAL_UNITS.map((u) => ({ value: u, label: UNIT_LABELS[u]() }))}
				bind:value={unit}
				class="w-full"
			/>
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="rp-next">{m.recurring_next_due()}</Field.FieldLabel>
			<Input
				id="rp-next"
				name="next_due_on"
				type="date"
				value={payment === null ? localToday() : (payment.nextDueOn ?? '')}
				required={payment === null}
			/>
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="rp-end">{m.recurring_end()}</Field.FieldLabel>
			<Input id="rp-end" name="end_on" type="date" value={payment?.endOn ?? ''} />
		</Field.Field>
	</div>
	<Field.Field>
		<Field.FieldLabel for="rp-note">{m.tx_note()}</Field.FieldLabel>
		<Textarea id="rp-note" name="note" value={payment?.note ?? ''} maxlength={2000} rows={2} />
	</Field.Field>
</FormDialog>
