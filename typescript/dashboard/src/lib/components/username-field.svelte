<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/** A form's field naming a member by username (`memberByUsername` in `#lib/server/admin.ts`). */
	let { id, field }: { id: string; field: RemoteFormField<string> } = $props();
</script>

<Field.Field>
	<Field.FieldLabel for={id}>{m.members_username()}</Field.FieldLabel>
	<Input {id} {...field.as('text')} autocomplete="off" autocapitalize="none" spellcheck="false" required />
</Field.Field>
