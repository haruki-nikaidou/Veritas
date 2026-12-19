<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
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

<Field.Field>
	<Field.FieldLabel for="{id}-name">{m.group_name()}</Field.FieldLabel>
	<Input id="{id}-name" {...fields.name.as('text', group?.name ?? '')} required />
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-slug">{m.group_slug()}</Field.FieldLabel>
	<Input
		id="{id}-slug"
		{...fields.slug.as('text', group?.slug ?? '')}
		autocapitalize="none"
		spellcheck="false"
		required
	/>
	<Field.FieldDescription>{m.group_slug_hint()}</Field.FieldDescription>
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-description">{m.group_description()}</Field.FieldLabel>
	<Textarea id="{id}-description" {...fields.description.as('text', group?.description ?? '')} />
</Field.Field>
