<script lang="ts">
	import MarkdownEditor from '#lib/components/markdown-editor.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The fields of a skill's form: its name, description, instructions in
	 * Markdown, and whether it is enabled. `id` prefixes the controls' IDs.
	 */
	let {
		id,
		skill
	}: {
		id: string;
		skill?: { name: string; description: string; body: string; enabled: boolean } | undefined;
	} = $props();
</script>

<Field.Field>
	<Field.FieldLabel for="{id}-name">{m.ai_skill_name()}</Field.FieldLabel>
	<Input
		id="{id}-name"
		name="name"
		value={skill?.name ?? ''}
		pattern={'[a-z0-9]+(\\-[a-z0-9]+)*'}
		maxlength={64}
		autocapitalize="none"
		spellcheck="false"
		required
	/>
	<Field.FieldDescription>{m.ai_skill_name_hint()}</Field.FieldDescription>
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-description">{m.ai_skill_description()}</Field.FieldLabel>
	<Input id="{id}-description" name="description" value={skill?.description ?? ''} maxlength={512} required />
</Field.Field>
<Field.Field>
	<Field.FieldLabel for="{id}-body">{m.ai_skill_body()}</Field.FieldLabel>
	<MarkdownEditor id="{id}-body" name="body" value={skill?.body ?? ''} maxlength={32000} required />
	<Field.FieldDescription>{m.ai_skill_body_hint()}</Field.FieldDescription>
</Field.Field>
<Field.Field orientation="horizontal">
	<Checkbox id="{id}-enabled" name="enabled" checked={skill?.enabled ?? true} />
	<Field.FieldLabel for="{id}-enabled">{m.ai_skill_enabled()}</Field.FieldLabel>
</Field.Field>
