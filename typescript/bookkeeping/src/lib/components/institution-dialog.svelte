<script lang="ts">
	import { TextInput } from 'carbon-components-svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { createInstitution, renameInstitution } from '#lib/accounts.remote.js';
	import type { InstitutionView } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';

	/**
	 * Add an institution, or rename `institution`. `owner` asks whose a new
	 * one is: with everyone's books.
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

	const rename = $derived(institution === null ? null : renameInstitution.for(institution.id));
	const save: FormInstance<object> = $derived(rename ?? createInstitution);
</script>

<FormDialog
	form={save}
	{label}
	title={institution === null ? m.institution_add() : m.institution_rename()}
	description={institution === null ? m.institution_add_description() : undefined}
	submit={m.save()}
	success={() => (institution === null ? m.done_institution_created() : m.done_institution_updated())}
	bind:open
>
	<TextInput
		id="institution-name"
		{...(rename ?? createInstitution).fields.name.as('text', institution?.name ?? '')}
		labelText={m.account_name()}
		required
		maxlength={64}
		autocomplete="off"
	/>
	{#if owner && institution === null}
		<TextInput
			id="institution-owner"
			{...createInstitution.fields.owner.as('text')}
			labelText={m.account_owner_username()}
			helperText={m.institution_owner_hint()}
			autocomplete="off"
		/>
	{/if}
</FormDialog>
