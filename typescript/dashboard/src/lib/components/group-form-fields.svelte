<script lang="ts">
	import { TextArea, TextInput } from 'carbon-components-svelte';
	import type { RemoteFormField } from '$app/server';
	import { m } from '#lib/paraglide/messages.js';

	/** The `name`, `slug` and `description` fields of a group's form, holding `group`'s values. */
	let {
		id,
		fields,
		group
	}: {
		id: string;
		fields: { name: RemoteFormField<string>; slug: RemoteFormField<string>; description: RemoteFormField<string> };
		group?: { name: string; slug: string; description: string } | undefined;
	} = $props();
</script>

<TextInput id="{id}-name" labelText={m.group_name()} {...fields.name.as('text', group?.name ?? '')} required />
<TextInput
	id="{id}-slug"
	labelText={m.group_slug()}
	helperText={m.group_slug_hint()}
	{...fields.slug.as('text', group?.slug ?? '')}
	autocapitalize="none"
	spellcheck="false"
	required
/>
<TextArea
	id="{id}-description"
	labelText={m.group_description()}
	{...fields.description.as('text', group?.description ?? '')}
/>