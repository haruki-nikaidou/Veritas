<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Book02Icon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { Badge } from 'ui-shadcn/badge';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import * as Table from 'ui-shadcn/table';
	import { m } from '#lib/paraglide/messages.js';
	import { deleteSkill, skillList } from '#lib/skills.remote.js';
</script>

<PageTitle parts={[m.nav_skills()]} />

<PageHeader>
	<h1 class="truncate text-sm font-medium">{m.nav_skills()}</h1>
</PageHeader>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-center gap-3">
			<div class="flex flex-col gap-1">
				<h2 class="text-xl font-semibold">{m.nav_skills()}</h2>
				<p class="text-muted">{m.ai_skill_page_description()}</p>
			</div>
			<div class="ms-auto">
				<Button href={resolve('/skills/new')}>{m.ai_skill_create()}</Button>
			</div>
		</div>

		<Deferred value={skillList()}>
			{#snippet children(skills)}
				{#if skills.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><HugeiconsIcon icon={Book02Icon} strokeWidth={2} /></Empty.Media>
							<Empty.Title>{m.ai_skill_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.ai_skill_name()}</Table.Head>
								<Table.Head>{m.ai_skill_description()}</Table.Head>
								<Table.Head>{m.ai_skill_state()}</Table.Head>
								<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each skills as skill (skill.name)}
								{@const href = resolve('/skills/[name]', { name: skill.name })}
								<Table.Row>
									<Table.Cell>
										<a {href} class="font-mono text-xs underline-offset-4 hover:underline">{skill.name}</a>
									</Table.Cell>
									<Table.Cell class="max-w-md truncate">{skill.description}</Table.Cell>
									<Table.Cell>
										{#if skill.enabled}
											<Badge variant="secondary">{m.ai_skill_state_enabled()}</Badge>
										{:else}
											<Badge variant="outline">{m.ai_skill_state_disabled()}</Badge>
										{/if}
									</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<Button {href} variant="outline" size="sm">{m.edit()}</Button>
											<ConfirmForm
												form={deleteSkill.for(skill.name)}
												label={m.delete()}
												title={m.ai_skill_delete_title({ skill: skill.name })}
												description={m.ai_skill_delete_description()}
												confirm={m.delete()}
												success={() => m.ai_skill_deleted()}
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
</div>
