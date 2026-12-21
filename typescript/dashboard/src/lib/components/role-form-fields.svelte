<script lang="ts">
	import { TextArea, TextInput } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';
	import { m } from '#lib/paraglide/messages.js';

	/** The `name` and `description` fields of a role's form, holding `role`'s values. */
	let {
		id,
		fields,
		role
	}: {
		id: string;
		fields: { name: RemoteFormField<string>; description: RemoteFormField<string> };
		role?: { name: string; description: string } | undefined;
	} = $props();
</script>

<TextInput id="{id}-name" labelText={m.role_name()} {...fields.name.as('text', role?.name ?? '')} required />
<TextArea
	id="{id}-description"
	labelText={m.role_description()}
	{...fields.description.as('text', role?.description ?? '')}
/>