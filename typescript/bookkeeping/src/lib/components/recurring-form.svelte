<script lang="ts">
	import { untrack } from 'svelte';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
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
		id
	}: {
		kind: RecurringKind;
		data: { all: boolean; platforms: Platform[] };
		id?: string | undefined;
	} = $props();

	const editor = $derived(await paymentEditor({ all: data.all, kind, id }));
	// An instance of the page's own, which goes with it, and its refusal too.
	const update = $derived(id === undefined ? null : updatePayment.for(id));
	const save = $derived(update ?? createPayment.for(kind));
	const fields = $derived(save.fields);

	// The form starts from the payment, and is the member's from then on.
	const payment = untrack(() => editor.payment);
	const usable = $derived(editor.accounts.filter((a) => !a.archived || a.id === payment?.accountId));

	let platform = $state(payment?.platform ?? '');
	let name = $state(payment?.name ?? '');
	let accountId = $state(payment?.accountId ?? untrack(() => usable[0]?.id ?? ''));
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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-2xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{title}</h1>
		<form {...save.enhance(keepValues)} class="flex flex-col gap-6">
			<FormAlert issues={save.fields.allIssues()} />
			{#if update !== null}
				<input {...update.fields.kind.as('hidden', kind)} />
			{/if}
			<Field.FieldGroup>
				{#if kind === 'subscription'}
					<Field.Field>
						<Field.FieldLabel for="rp-platform">{m.recurring_platform()}</Field.FieldLabel>
						<FormSelect
							id="rp-platform"
							name={fields.platform.as('text').name}
							items={[
								...data.platforms.map((p) => ({ value: p.key, label: p.name })),
								{ value: '', label: m.recurring_platform_other() }
							]}
							bind:value={
								() => platform,
								(next) => {
									const before = data.platforms.find((p) => p.key === platform)?.name ?? '';
									platform = next;
									if (name === '' || name === before) name = data.platforms.find((p) => p.key === next)?.name ?? '';
								}
							}
							class="w-full"
						/>
					</Field.Field>
				{/if}
				<Field.Field>
					<Field.FieldLabel for="rp-name">{m.recurring_name()}</Field.FieldLabel>
					<Input id="rp-name" name={fields.name.as('text').name} bind:value={name} required maxlength={64} autocomplete="off" />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="rp-account">{m.recurring_account()}</Field.FieldLabel>
					<FormCombobox
						id="rp-account"
						name={fields.account.as('text').name}
						items={usable.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))}
						bind:value={accountId}
						required
					/>
				</Field.Field>
				<Field.Field orientation="horizontal">
					<Field.FieldLabel for="rp-varies">{m.recurring_varies()}</Field.FieldLabel>
					<Switch
						id="rp-varies"
						name={fields.varies.as('checkbox').name}
						bind:checked={
							() => varies,
							(next) => {
								varies = next;
								if (next) autoRecord = false;
							}
						}
					/>
				</Field.Field>
				{#if !varies}
					<Field.Field>
						<Field.FieldLabel for="rp-amount">
							{m.tx_amount()}{account ? ` (${account.currency})` : ''}
						</Field.FieldLabel>
						<Input
							id="rp-amount"
							name={fields.amount.as('text').name}
							value={amount}
							inputmode="decimal"
							required
							autocomplete="off"
						/>
					</Field.Field>
				{/if}
				<Field.Field>
					<Field.FieldLabel for="rp-target">{m.recurring_pays_off()}</Field.FieldLabel>
					<FormCombobox
						id="rp-target"
						name={fields.transfer_account.as('text').name}
						items={[
							{ value: '', label: m.recurring_pays_off_none() },
							...targets.map((a) => ({ value: a.id, label: accountLabel(a) }))
						]}
						bind:value={targetId}
					/>
				</Field.Field>
				{#if !transfer}
					<Field.Field>
						<Field.FieldLabel for="rp-category">{m.tx_category()}</Field.FieldLabel>
						<FormSelect
							id="rp-category"
							name={fields.category.as('text').name}
							items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(editor.categories, 'expense')]}
							bind:value={categoryId}
							class="w-full"
						/>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Field.FieldContent>
							<Field.FieldLabel for="rp-public">{m.tx_public()}</Field.FieldLabel>
							<Field.FieldDescription>{m.recurring_public_hint()}</Field.FieldDescription>
						</Field.FieldContent>
						<Switch id="rp-public" name={fields.public.as('checkbox').name} bind:checked={isPublic} />
					</Field.Field>
				{/if}
				<Field.Field orientation="horizontal">
					<Field.FieldContent>
						<Field.FieldLabel for="rp-auto">{m.recurring_auto()}</Field.FieldLabel>
						<Field.FieldDescription>{m.recurring_auto_hint()}</Field.FieldDescription>
					</Field.FieldContent>
					<Switch
						id="rp-auto"
						name={fields.auto_record.as('checkbox').name}
						bind:checked={() => autoRecord && !varies, (next) => (autoRecord = next)}
						disabled={varies}
					/>
				</Field.Field>
				<div class="grid grid-cols-2 gap-4">
					<Field.Field>
						<Field.FieldLabel for="rp-count">{m.recurring_every()}</Field.FieldLabel>
						<Input
							id="rp-count"
							name={fields.interval_count.as('text').name}
							type="number"
							min={1}
							max={366}
							value={String(payment?.intervalCount ?? 1)}
							required
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="rp-unit">{m.recurring_unit()}</Field.FieldLabel>
						<FormSelect
							id="rp-unit"
							name={fields.interval_unit.as('text').name}
							items={INTERVAL_UNITS.map((u) => ({ value: u, label: UNIT_LABELS[u]() }))}
							bind:value={unit}
							class="w-full"
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="rp-next">{m.recurring_next_due()}</Field.FieldLabel>
						<DatePicker
							id="rp-next"
							name={fields.next_due_on.as('text').name}
							value={payment === null ? localToday() : (payment.nextDueOn ?? '')}
							required={payment === null}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="rp-end">{m.recurring_end()}</Field.FieldLabel>
						<DatePicker id="rp-end" name={fields.end_on.as('text').name} value={payment?.endOn ?? ''} />
					</Field.Field>
				</div>
				<Field.Field>
					<Field.FieldLabel for="rp-note">{m.tx_note()}</Field.FieldLabel>
					<Textarea id="rp-note" name={fields.note.as('text').name} value={payment?.note ?? ''} maxlength={2000} rows={2} />
				</Field.Field>
			</Field.FieldGroup>
			<div class="flex justify-end gap-2">
				<Button href={paymentsPath(kind)} variant="ghost">{m.dialog_cancel()}</Button>
				<Button type="submit">{m.save()}</Button>
			</div>
		</form>
	</div>
</div>
