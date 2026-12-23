<script lang="ts">
	import { resolve } from '$app/paths';
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from 'ui-shadcn/breadcrumb';
	import { Button } from 'ui-shadcn/button';
	import * as Field from 'ui-shadcn/field';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { createSkill } from '#lib/skills.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	// A created skill opens its own page; only a refusal comes back here.
	toastForm(
		() => createSkill,
		() => null
	);
</script>

<PageTitle parts={[m.ai_skill_new(), m.nav_skills()]} />

<PageHeader>
	<Breadcrumb.Root>
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/skills')}>{m.nav_skills()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item>
				<Breadcrumb.Page>{m.ai_skill_new()}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h2 class="text-xl font-semibold">{m.ai_skill_new()}</h2>

		<form {...createSkill.enhance(keepValues)}>
			<Field.FieldGroup>
				<SkillFormFields id="skill" fields={createSkill.fields} />
				<Button type="submit" class="self-start">{m.ai_skill_create_submit()}</Button>
			</Field.FieldGroup>
		</form>
	</div>
</div>
