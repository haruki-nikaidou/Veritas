<script lang="ts">
	import { TextArea, TextInput } from 'carbon-components-svelte';
	import FieldGrid from '#lib/components/field-grid.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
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
	kind="primary"
	title={account === null ? m.account_add() : m.account_edit()}
	submit={m.save()}
	success={() => (account === null ? m.done_account_created() : m.done_account_updated())}
	bind:open
>
	<TextInput
		id="account-name"
		{...fields.name.as('text', account?.name ?? '')}
		labelText={m.account_name()}
		required
		maxlength={64}
		autocomplete="off"
	/>
	<FormSelect
		id="account-institution"
		name={fields.institution.as('text').name}
		label={m.institution_label()}
		items={institutionItems}
		bind:value={institutionId}
	/>
	<FieldGrid>
		<FormSelect
			id="account-kind"
			name={fields.kind.as('text').name}
			label={m.account_kind()}
			items={ACCOUNT_KINDS.map((k) => ({ value: k, label: accountKindLabel(k) }))}
			bind:value={kind}
		/>
		<FormCombobox
			id="account-currency"
			name={update === null ? createAccount.fields.currency.as('text').name : undefined}
			label={m.account_currency()}
			items={currencies.map((c) => ({ value: c.code, label: c.code }))}
			bind:value={currency}
			disabled={account !== null}
			required
		/>
	</FieldGrid>
	<TextInput
		id="account-opening"
		{...fields.opening_balance.as('text', opening)}
		labelText={m.account_opening()}
		helperText={m.account_opening_hint()}
		inputmode="decimal"
		autocomplete="off"
	/>
	{#if owner && account === null}
		<TextInput
			id="account-owner"
			{...createAccount.fields.owner.as('text')}
			labelText={m.account_owner_username()}
			helperText={m.account_owner_hint()}
			autocomplete="off"
		/>
	{/if}
	<TextArea
		id="account-note"
		{...fields.note.as('text', account?.note ?? '')}
		labelText={m.tx_note()}
		maxlength={2000}
		rows={2}
	/>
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
