<script lang="ts">
	import { untrack } from 'svelte';
	import { enhance } from '$app/forms';
	import DatePicker from '#lib/components/date-picker.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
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
	import { paymentsPath } from '#lib/paths.js';

	/**
	 * The page that adds a bill or a subscription (`kind`), or edits
	 * `data.payment`, which is of that kind. Posts to its own page, whose
	 * action goes back to the list; a refused form stays, with its error.
	 * The page makes it anew for another payment.
	 */
	let {
		kind,
		data,
		form
	}: {
		kind: RecurringKind;
		data: {
			payment: RecurringView | null;
			accounts: AccountView[];
			categories: CategoryView[];
			currencies: CurrencyView[];
			platforms: Platform[];
		};
		form: object | null | undefined;
	} = $props();

	// The form starts from the payment, and is the member's from then on.
	const payment = untrack(() => data.payment);
	const usable = $derived(data.accounts.filter((a) => !a.archived || a.id === payment?.accountId));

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
		payment?.amount == null ? '' : decimalOf(payment.amount, exponentOf(data.currencies, payment.currency))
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
		<form method="POST" class="flex flex-col gap-6" use:enhance>
			<FormAlert {form} />
			<Field.FieldGroup>
				{#if kind === 'subscription'}
					<Field.Field>
						<Field.FieldLabel for="rp-platform">{m.recurring_platform()}</Field.FieldLabel>
						<FormSelect
							id="rp-platform"
							name="platform"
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
					<Input id="rp-name" name="name" bind:value={name} required maxlength={64} autocomplete="off" />
				</Field.Field>
				<Field.Field>
					<Field.FieldLabel for="rp-account">{m.recurring_account()}</Field.FieldLabel>
					<FormSelect
						id="rp-account"
						name="account"
						items={usable.map((a) => ({ value: a.id, label: `${accountLabel(a)} (${a.currency})` }))}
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
						<Field.FieldLabel for="rp-amount">
							{m.tx_amount()}{account ? ` (${account.currency})` : ''}
						</Field.FieldLabel>
						<Input id="rp-amount" name="amount" value={amount} inputmode="decimal" required autocomplete="off" />
					</Field.Field>
				{/if}
				<Field.Field>
					<Field.FieldLabel for="rp-target">{m.recurring_pays_off()}</Field.FieldLabel>
					<FormSelect
						id="rp-target"
						name="transfer_account"
						items={[
							{ value: '', label: m.recurring_pays_off_none() },
							...targets.map((a) => ({ value: a.id, label: accountLabel(a) }))
						]}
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
							items={[{ value: '', label: m.tx_uncategorized() }, ...categoryItems(data.categories, 'expense')]}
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
						<Input
							id="rp-count"
							name="interval_count"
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
							name="interval_unit"
							items={INTERVAL_UNITS.map((u) => ({ value: u, label: UNIT_LABELS[u]() }))}
							bind:value={unit}
							class="w-full"
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="rp-next">{m.recurring_next_due()}</Field.FieldLabel>
						<DatePicker
							id="rp-next"
							name="next_due_on"
							value={payment === null ? localToday() : (payment.nextDueOn ?? '')}
							required={payment === null}
						/>
					</Field.Field>
					<Field.Field>
						<Field.FieldLabel for="rp-end">{m.recurring_end()}</Field.FieldLabel>
						<DatePicker id="rp-end" name="end_on" value={payment?.endOn ?? ''} />
					</Field.Field>
				</div>
				<Field.Field>
					<Field.FieldLabel for="rp-note">{m.tx_note()}</Field.FieldLabel>
					<Textarea id="rp-note" name="note" value={payment?.note ?? ''} maxlength={2000} rows={2} />
				</Field.Field>
			</Field.FieldGroup>
			<div class="flex justify-end gap-2">
				<Button href={paymentsPath(kind)} variant="ghost">{m.dialog_cancel()}</Button>
				<Button type="submit">{m.save()}</Button>
			</div>
		</form>
	</div>
</div>
