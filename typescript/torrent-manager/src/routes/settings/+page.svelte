<script lang="ts">
	import { enhance } from '$app/forms';
	import { IconCategory } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	const DONE = {
		category_created: m.settings_category_created,
		category_renamed: m.settings_category_renamed,
		category_deleted: m.settings_category_deleted,
		sources_saved: m.settings_sources_saved
	};

	toastResults(
		() => form,
		(result) => DONE[result.done]()
	);
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-8">
		<h1 class="text-2xl font-semibold">{m.nav_settings()}</h1>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.settings_categories()}</h2></Card.Title>
				<Card.Description>{m.settings_categories_description()}</Card.Description>
				<Card.Action>
					<FormDialog
						action="?/createCategory"
						label={m.settings_category_create()}
						title={m.settings_category_create()}
						submit={m.create()}
						variant="default"
					>
						<Field.Field>
							<Field.FieldLabel for="create-name">{m.settings_category_name()}</Field.FieldLabel>
							<Input id="create-name" name="name" maxlength={64} required autocomplete="off" />
						</Field.Field>
					</FormDialog>
				</Card.Action>
			</Card.Header>
			<Card.Content>
				{#if data.categories.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconCategory /></Empty.Media>
							<Empty.Title>{m.settings_categories_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.settings_category_name()}</Table.Head>
								<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each data.categories as category (category.id)}
								<Table.Row>
									<Table.Cell>{category.name}</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<FormDialog
												action="?/renameCategory"
												label={m.action_rename()}
												title={m.settings_category_rename()}
												submit={m.action_rename()}
												fields={{ id: category.id }}
											>
												<Field.Field>
													<Field.FieldLabel for="rename-{category.id}">
														{m.settings_category_name()}
													</Field.FieldLabel>
													<Input
														id="rename-{category.id}"
														name="name"
														value={category.name}
														maxlength={64}
														required
														autocomplete="off"
													/>
												</Field.Field>
											</FormDialog>
											<ConfirmForm
												action="?/deleteCategory"
												label={m.action_delete()}
												title={m.settings_category_delete_title({ name: category.name })}
												description={m.settings_category_delete_description()}
												confirm={m.action_delete()}
												fields={{ id: category.id }}
											/>
										</div>
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			</Card.Content>
		</Card.Root>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.settings_sources()}</h2></Card.Title>
				<Card.Description>{m.settings_sources_description()}</Card.Description>
			</Card.Header>
			<Card.Content>
				<form
					method="POST"
					action={formAction('setSources')}
					use:enhance={() =>
						({ update }) =>
							update({ reset: false })}
				>
					<Field.FieldGroup>
						<Field.Field>
							<Field.FieldLabel for="sources-hosts">{m.settings_sources_hosts()}</Field.FieldLabel>
							<Textarea
								id="sources-hosts"
								name="hosts"
								rows={8}
								value={data.hosts.join('\n')}
								spellcheck={false}
								autocomplete="off"
								class="font-mono"
							/>
							<Field.FieldDescription>{m.settings_sources_hint()}</Field.FieldDescription>
						</Field.Field>
						<Button type="submit" class="self-start">{m.save()}</Button>
					</Field.FieldGroup>
				</form>
			</Card.Content>
		</Card.Root>
	</div>
</div>
