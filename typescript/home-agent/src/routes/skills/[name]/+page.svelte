<script lang="ts">
	import { resolve } from '$app/paths';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from 'ui-shadcn/breadcrumb';
	import { Button } from 'ui-shadcn/button';
	import * as Field from 'ui-shadcn/field';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { deleteOpenSkill, skill as loadSkill, updateSkill } from '#lib/skills.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const skill = $derived(await loadSkill(params.name));
	const save = $derived(updateSkill.for(skill.name));

	toastForm(
		() => save,
		() => m.ai_skill_updated()
	);
</script>

<PageTitle parts={[skill.name, m.nav_skills()]} />

<PageHeader>
	<Breadcrumb.Root class="min-w-0">
		<Breadcrumb.List>
			<Breadcrumb.Item>
				<Breadcrumb.Link href={resolve('/skills')}>{m.nav_skills()}</Breadcrumb.Link>
			</Breadcrumb.Item>
			<Breadcrumb.Separator />
			<Breadcrumb.Item class="min-w-0">
				<Breadcrumb.Page class="truncate font-mono">{skill.name}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center gap-3">
			<h2 class="min-w-0 truncate font-mono text-xl font-semibold">{skill.name}</h2>
			<div class="ms-auto">
				<ConfirmForm
					form={deleteOpenSkill.for(skill.name)}
					label={m.delete()}
					title={m.ai_skill_delete_title({ skill: skill.name })}
					description={m.ai_skill_delete_description()}
					confirm={m.delete()}
				/>
			</div>
		</div>

		<form {...save.enhance(keepValues)}>
			<Field.FieldGroup>
				<SkillFormFields id="skill" fields={save.fields} {skill} />
				<Button type="submit" class="self-start">{m.save()}</Button>
			</Field.FieldGroup>
		</form>
	</div>
</div>
