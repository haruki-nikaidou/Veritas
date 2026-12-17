<script lang="ts">
	import { enhance } from '$app/forms';
	import { resolve } from '$app/paths';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	const skill = $derived(data.skill);

	toastResults(
		() => form,
		(result) => (result.done === 'saved' ? m.ai_skill_updated() : null)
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
			<h1 class="font-mono text-2xl font-semibold">{skill.name}</h1>
			{#if skill.updatedAt}
				<p class="text-sm text-muted-foreground">{m.ai_skill_updated_on({ date: formatDate(skill.updatedAt) })}</p>
			{/if}
		</div>
		<div class="ms-auto">
			<ConfirmForm
				action="?/delete"
				label={m.upstream_delete()}
				title={m.ai_skill_delete_title({ skill: skill.name })}
				description={m.ai_skill_delete_description()}
			/>
		</div>
	</div>

	<form method="POST" action={formAction('update')} use:enhance={() => ({ update }) => update({ reset: false })}>
		<Field.FieldGroup>
			<SkillFormFields id="skill" {skill} />
			<Button type="submit" class="self-start">{m.save()}</Button>
		</Field.FieldGroup>
	</form>
</div>
