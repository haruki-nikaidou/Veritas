<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import MarkdownEditor from '#lib/components/markdown-editor.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of a skill's form (`skillForm` in `#lib/server/skills.ts`
	 * reads them): its name, description, instructions in Markdown, and
	 * whether it is enabled. `id` prefixes the controls' IDs.
	 */
	let {
		id,
		fields,
		skill
	}: {
		id: string;
		fields: {
			name: RemoteFormField<string>;
			description: RemoteFormField<string>;
			body: RemoteFormField<string>;
			enabled: RemoteFormField<boolean>;
		};
		skill?: { name: string; description: string; body: string; enabled: boolean } | undefined;
	} = $props();
</script>

<Field.Field>
	<Field.FieldLabel for="{id}-name">{m.ai_skill_name()}</Field.FieldLabel>
	<Input
		id="{id}-name"
		{...fields.name.as('text', skill?.name ?? '')}
		pattern={'[a-z0-9]+(\\-[a-z0-9]+)*'}
		maxlength={64}
		autocapitalize="none"
		spellcheck="false"
		readonly={skill !== undefined}
		required
	/>
	<Field.FieldDescription>
		{skill === undefined ? m.ai_skill_name_hint() : m.ai_skill_name_fixed()}
	</Field.FieldDescription>
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-description">{m.ai_skill_description()}</Field.FieldLabel>
	<Input id="{id}-description" {...fields.description.as('text', skill?.description ?? '')} maxlength={512} required />
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-body">{m.ai_skill_body()}</Field.FieldLabel>
	<MarkdownEditor
		id="{id}-body"
		name={fields.body.as('text').name}
		value={skill?.body ?? ''}
		maxlength={32000}
		required
	/>
	<Field.FieldDescription>{m.ai_skill_body_hint()}</Field.FieldDescription>
</Field.Field>
<Field.Field orientation="horizontal">
	<Checkbox id="{id}-enabled" name={fields.enabled.as('checkbox').name} checked={skill?.enabled ?? true} />
	<Field.FieldLabel for="{id}-enabled">{m.ai_skill_enabled()}</Field.FieldLabel>
</Field.Field>
