<script lang="ts">
	import { resolve } from '$app/paths';
	import { formatDate } from '#lib/admin.js';
	import { aiSkill, deleteOpenSkill, updateSkill } from '#lib/ai-skills.remote.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const skill = $derived(await aiSkill(params.id));
	const save = $derived(updateSkill.for(skill.id));

	toastForm(
		() => save,
		() => m.ai_skill_updated()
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
				<Breadcrumb.Page>{skill.name}</Breadcrumb.Page>
			</Breadcrumb.Item>
		</Breadcrumb.List>
	</Breadcrumb.Root>

	<div class="flex flex-wrap items-center gap-3">
		<div class="flex flex-col gap-1">
			<h2 class="font-mono text-xl font-semibold">{skill.name}</h2>
			{#if skill.updatedAt}
				<p class="text-sm text-muted-foreground">{m.ai_skill_updated_on({ date: formatDate(skill.updatedAt) })}</p>
			{/if}
		</div>
		<div class="ms-auto">
			<ConfirmForm
				form={deleteOpenSkill.for(skill.id)}
				label={m.upstream_delete()}
				title={m.ai_skill_delete_title({ skill: skill.name })}
				description={m.ai_skill_delete_description()}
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
