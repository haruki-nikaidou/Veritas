<script lang="ts">
	import { IconBook } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	type Skill = Awaited<typeof data.skills>[number];

	toastResults(
		() => form,
		(result) => {
			switch (result.done) {
				case 'skill_created':
					return m.ai_skill_created();
				case 'skill_updated':
					return m.ai_skill_updated();
				case 'skill_deleted':
					return m.ai_skill_deleted();
			}
		}
	);
</script>

{#snippet skillFields(id: string, skill?: Skill)}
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
		<Textarea id="{id}-body" name="body" rows={16} maxlength={32000} value={skill?.body ?? ''} required />
	</Field.Field>
	<Field.Field orientation="horizontal">
		<Checkbox id="{id}-enabled" name="enabled" checked={skill?.enabled ?? true} />
		<Field.FieldLabel for="{id}-enabled">{m.ai_skill_enabled()}</Field.FieldLabel>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-4">
	<div class="flex flex-wrap items-center gap-3">
		<div class="flex flex-col gap-1">
			<h2 class="text-xl font-semibold">{m.ai_nav_skills()}</h2>
			<p class="text-sm text-muted-foreground">{m.ai_skill_page_description()}</p>
		</div>
		<div class="ms-auto">
			<FormDialog
				action="?/create"
				label={m.ai_skill_create()}
				title={m.ai_skill_create()}
				submit={m.ai_skill_create_submit()}
				variant="default"
				size="default"
			>
				{@render skillFields('create')}
			</FormDialog>
		</div>
	</div>

	<Deferred value={data.skills}>
		{#snippet children(skills)}
			{#if skills.length === 0}
				<Empty.Root class="border border-dashed">
					<Empty.Header>
						<Empty.Media variant="icon"><IconBook /></Empty.Media>
						<Empty.Title>{m.ai_skill_none()}</Empty.Title>
					</Empty.Header>
				</Empty.Root>
			{:else}
				<Table.Root>
					<Table.Header>
						<Table.Row>
							<Table.Head>{m.ai_skill_name()}</Table.Head>
							<Table.Head>{m.ai_skill_description()}</Table.Head>
							<Table.Head>{m.upstream_state()}</Table.Head>
							<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
						</Table.Row>
					</Table.Header>
					<Table.Body>
						{#each skills as skill (skill.id)}
							<Table.Row>
								<Table.Cell><code class="text-xs">{skill.name}</code></Table.Cell>
								<Table.Cell class="max-w-md truncate">{skill.description}</Table.Cell>
								<Table.Cell>
									{#if skill.enabled}
										<Badge variant="secondary">{m.upstream_state_enabled()}</Badge>
									{:else}
										<Badge variant="outline">{m.upstream_state_disabled()}</Badge>
									{/if}
								</Table.Cell>
								<Table.Cell>
									<div class="flex justify-end gap-2">
										<FormDialog
											action="?/update"
											label={m.upstream_edit()}
											title={m.ai_skill_edit_title({ skill: skill.name })}
											submit={m.save()}
											fields={{ id: skill.id }}
										>
											{@render skillFields(`edit-${skill.id}`, skill)}
										</FormDialog>
										<ConfirmForm
											action="?/delete"
											label={m.upstream_delete()}
											title={m.ai_skill_delete_title({ skill: skill.name })}
											description={m.ai_skill_delete_description()}
											fields={{ id: skill.id }}
										/>
									</div>
								</Table.Cell>
							</Table.Row>
						{/each}
					</Table.Body>
				</Table.Root>
			{/if}
		{/snippet}
	</Deferred>
</div>
