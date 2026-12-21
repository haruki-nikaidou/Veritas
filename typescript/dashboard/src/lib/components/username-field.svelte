<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import UsernameCombobox from '#lib/components/username-combobox.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * A form's required field naming a member, or a service account, by
	 * username, picked from the directory (`memberByUsername` and
	 * `serviceAccountByUsername` in `#lib/server/admin.ts` read it).
	 */
	let {
		id,
		field,
		kind = 'member'
	}: { id: string; field: RemoteFormField<string>; kind?: 'member' | 'service_account' } = $props();
</script>

<UsernameCombobox {id} name={field.as('text').name} labelText={m.members_username()} {kind} required />