<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconBook } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		(result) => (result.done === 'skill_deleted' ? m.ai_skill_deleted() : null)
	);
</script>

<div class="flex flex-col gap-6">
	<div class="flex flex-wrap items-center gap-3">
		<div class="flex flex-col gap-1">
			<h1 class="text-2xl font-semibold">{m.ai_nav_skills()}</h1>
			<p class="text-muted-foreground">{m.ai_skill_page_description()}</p>
		</div>
		<div class="ms-auto">
			<Button href={resolve('/(admin)/admin/ai-agent/skills/new')}>{m.ai_skill_create()}</Button>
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
							{@const href = resolve('/(admin)/admin/ai-agent/skills/[id]', { id: skill.id })}
							<Table.Row>
								<Table.Cell>
									<a {href} class="font-mono text-xs underline-offset-4 hover:underline">{skill.name}</a>
								</Table.Cell>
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
										<Button {href} variant="outline" size="sm">{m.upstream_edit()}</Button>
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
