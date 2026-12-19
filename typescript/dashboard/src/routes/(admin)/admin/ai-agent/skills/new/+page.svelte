<script lang="ts">
	import { resolve } from '$app/paths';
	import { createSkill } from '#lib/ai-skills.remote.js';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	// A created skill opens its own page; only a refusal comes back here.
	toastForm(
		() => createSkill,
		() => null
	);
</script>

<div class="flex flex-col gap-6">
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/(admin)/admin/ai-agent/skills')}>{m.ai_nav_skills()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{m.ai_skill_new()}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>

	<h2 class="text-xl font-semibold">{m.ai_skill_new()}</h2>

	<form {...createSkill.enhance(keepValues)}>
		<Field.FieldGroup>
			<SkillFormFields id="skill" fields={createSkill.fields} />
			<Button type="submit" class="self-start">{m.ai_skill_create_submit()}</Button>
		</Field.FieldGroup>
	</form>
</div>
