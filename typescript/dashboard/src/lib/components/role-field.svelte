<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import FormSelect from '#lib/components/form-select.svelte';
	import { m } from '#lib/paraglide/messages.js';

	/** A form's role field (`role_id`): one of `roles`. */
	let { id, field, roles }: { id: string; field: RemoteFormField<string>; roles: { id: string; name: string }[] } =
		$props();
</script>

<FormSelect
	{id}
	name={field.as('text').name}
	labelText={m.grant_role()}
	required
	value={roles[0]?.id}
	items={roles.map((role) => ({ value: role.id, label: role.name }))}
/>