<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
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

<Field.Field>
	<Field.FieldLabel for="{id}-name">{m.role_name()}</Field.FieldLabel>
	<Input id="{id}-name" {...fields.name.as('text', role?.name ?? '')} required />
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-description">{m.role_description()}</Field.FieldLabel>
	<Textarea id="{id}-description" {...fields.description.as('text', role?.description ?? '')} />
</Field.Field>
