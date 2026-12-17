<script lang="ts">
	import { enhance } from '$app/forms';
	import { resolve } from '$app/paths';
	import SkillFormFields from '#lib/components/skill-form-fields.svelte';
	import * as Breadcrumb from '#lib/components/ui/breadcrumb/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { form }: PageProps = $props();

	// A created skill opens its own page; only a refusal comes back here.
	toastResults(
		() => form,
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

	<h1 class="text-2xl font-semibold">{m.ai_skill_new()}</h1>

	<form method="POST" action={formAction('create')} use:enhance={() => ({ update }) => update({ reset: false })}>
		<Field.FieldGroup>
			<SkillFormFields id="skill" />
			<Button type="submit" class="self-start">{m.ai_skill_create_submit()}</Button>
		</Field.FieldGroup>
	</form>
</div>
