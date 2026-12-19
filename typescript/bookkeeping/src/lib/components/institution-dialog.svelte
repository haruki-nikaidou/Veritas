<script lang="ts">
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import type { InstitutionView } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * Add an institution, or rename `institution`. `owner` asks whose a new
	 * one is: with everyone's books. Posts to the Accounts page's actions.
	 */
	let {
		institution = null,
		owner = false,
		label,
		open = $bindable(false)
	}: {
		institution?: InstitutionView | null;
		owner?: boolean;
		label?: string | undefined;
		open?: boolean;
	} = $props();
</script>

<FormDialog
	action={institution === null ? '?/createInstitution' : '?/renameInstitution'}
	{label}
	title={institution === null ? m.institution_add() : m.institution_rename()}
	description={institution === null ? m.institution_add_description() : undefined}
	submit={m.save()}
	fields={institution === null ? {} : { id: institution.id }}
	bind:open
>
	<Field.Field>
		<Field.FieldLabel for="institution-name">{m.account_name()}</Field.FieldLabel>
		<Input id="institution-name" name="name" value={institution?.name ?? ''} required maxlength={64} autocomplete="off" />
	</Field.Field>
	{#if owner && institution === null}
		<Field.Field>
			<Field.FieldLabel for="institution-owner">{m.account_owner_username()}</Field.FieldLabel>
			<Input id="institution-owner" name="owner" autocomplete="off" />
			<Field.FieldDescription>{m.institution_owner_hint()}</Field.FieldDescription>
		</Field.Field>
	{/if}
</FormDialog>
