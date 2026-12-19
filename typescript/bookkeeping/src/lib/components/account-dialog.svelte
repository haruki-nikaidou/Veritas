<script lang="ts">
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { createAccount, updateAccount } from '#lib/accounts.remote.js';
	import {
		ACCOUNT_KINDS,
		exponentOf,
		type AccountView,
		type CurrencyView,
		type InstitutionView
	} from '#lib/books.js';
	import { accountKindLabel } from '#lib/labels.js';
	import { decimalOf } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';

	/**
	 * Open an account, or edit `account` (whose owner and currency stay).
	 * `owner` asks whose account a new one is: with everyone's books, where
	 * `institutions` are everyone's and named with their owner.
	 */
	let {
		currencies,
		institutions,
		account = null,
		owner = false,
		label,
		open = $bindable(false)
	}: {
		currencies: CurrencyView[];
		institutions: InstitutionView[];
		account?: AccountView | null;
		owner?: boolean;
		label?: string | undefined;
		open?: boolean;
	} = $props();

	const update = $derived(account === null ? null : updateAccount.for(account.id));
	const save: FormInstance<object> = $derived(update ?? createAccount);
	const fields = $derived((update ?? createAccount).fields);

	let kind = $derived<string>(account?.kind ?? 'bank');
	let currency = $derived(account?.currency ?? currencies.find((c) => c.isBase)?.code ?? '');
	let institutionId = $derived(account?.institutionId ?? '');
	const opening = $derived(
		account === null ? '' : decimalOf(account.openingBalance, exponentOf(currencies, account.currency))
	);
	/** An account stays with its owner, so only the owner's institutions are offered. */
	const institutionItems = $derived([
		{ value: '', label: m.institution_none() },
		...institutions
			.filter((i) => account === null || i.ownerId === account.ownerId)
			.map((i) => ({
				value: i.id,
				label: owner && account === null && i.ownerName ? `${i.ownerName} · ${i.name}` : i.name
			}))
	]);
</script>

<FormDialog
	form={save}
	{label}
	variant="default"
	title={account === null ? m.account_add() : m.account_edit()}
	submit={m.save()}
	success={() => (account === null ? m.done_account_created() : m.done_account_updated())}
	bind:open
>
	<Field.Field>
		<Field.FieldLabel for="account-name">{m.account_name()}</Field.FieldLabel>
		<Input id="account-name" {...fields.name.as('text', account?.name ?? '')} required maxlength={64} autocomplete="off" />
	</Field.Field>
	<Field.Field>
		<Field.FieldLabel for="account-institution">{m.institution_label()}</Field.FieldLabel>
		<FormSelect
			id="account-institution"
			name={fields.institution.as('text').name}
			items={institutionItems}
			bind:value={institutionId}
			class="w-full"
		/>
	</Field.Field>
	<div class="grid grid-cols-2 gap-4">
		<Field.Field>
			<Field.FieldLabel for="account-kind">{m.account_kind()}</Field.FieldLabel>
			<FormSelect
				id="account-kind"
				name={fields.kind.as('text').name}
				items={ACCOUNT_KINDS.map((k) => ({ value: k, label: accountKindLabel(k) }))}
				bind:value={kind}
				class="w-full"
			/>
		</Field.Field>
		<Field.Field>
			<Field.FieldLabel for="account-currency">{m.account_currency()}</Field.FieldLabel>
			<FormCombobox
				id="account-currency"
				name={update === null ? createAccount.fields.currency.as('text').name : undefined}
				items={currencies.map((c) => ({ value: c.code, label: c.code }))}
				bind:value={currency}
				disabled={account !== null}
				required
			/>
		</Field.Field>
	</div>
	<Field.Field>
		<Field.FieldLabel for="account-opening">{m.account_opening()}</Field.FieldLabel>
		<Input id="account-opening" {...fields.opening_balance.as('text', opening)} inputmode="decimal" autocomplete="off" />
		<Field.FieldDescription>{m.account_opening_hint()}</Field.FieldDescription>
	</Field.Field>
	{#if owner && account === null}
		<Field.Field>
			<Field.FieldLabel for="account-owner">{m.account_owner_username()}</Field.FieldLabel>
			<Input id="account-owner" {...createAccount.fields.owner.as('text')} autocomplete="off" />
			<Field.FieldDescription>{m.account_owner_hint()}</Field.FieldDescription>
		</Field.Field>
	{/if}
	<Field.Field>
		<Field.FieldLabel for="account-note">{m.tx_note()}</Field.FieldLabel>
		<Textarea id="account-note" {...fields.note.as('text', account?.note ?? '')} maxlength={2000} rows={2} />
	</Field.Field>
	{#if update !== null && account !== null}
		<SwitchField
			id="account-archived"
			name={update.fields.archived.as('checkbox').name}
			label={m.account_archived()}
			description={m.account_archived_hint()}
			checked={account.archived}
		/>
	{/if}
</FormDialog>
