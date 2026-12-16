<script lang="ts">
	import { IconCategory } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	const DONE = {
		category_created: m.category_created,
		category_renamed: m.category_renamed,
		category_deleted: m.category_deleted
	};

	toastResults(
		() => form,
		(result) => DONE[result.done]()
	);
</script>

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_metadata()}</h1>

		<Card.Root>
			<Card.Header>
				<Card.Title><h2>{m.categories_title()}</h2></Card.Title>
				<Card.Description>{m.categories_description()}</Card.Description>
				{#if data.can.manage}
					<Card.Action>
						<FormDialog
							action="?/createCategory"
							label={m.category_create()}
							title={m.category_create()}
							submit={m.create()}
							variant="default"
						>
							<Field.Field>
								<Field.FieldLabel for="create-name">{m.category_name()}</Field.FieldLabel>
								<Input id="create-name" name="name" maxlength={64} required autocomplete="off" />
							</Field.Field>
						</FormDialog>
					</Card.Action>
				{/if}
			</Card.Header>
			<Card.Content>
				{#if data.categories.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconCategory /></Empty.Media>
							<Empty.Title>{m.categories_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Item.Group class="gap-2">
						{#each data.categories as category (category.id)}
							<Item.Root variant="outline" size="sm">
								<Item.Media variant="icon"><IconCategory /></Item.Media>
								<Item.Content>
									<Item.Title>{category.name}</Item.Title>
								</Item.Content>
								{#if data.can.manage}
									<Item.Actions>
										<FormDialog
											action="?/renameCategory"
											label={m.action_rename()}
											title={m.category_rename()}
											submit={m.action_rename()}
											fields={{ id: category.id }}
										>
											<Field.Field>
												<Field.FieldLabel for="rename-{category.id}">{m.category_name()}</Field.FieldLabel>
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
											title={m.category_delete_title({ name: category.name })}
											description={m.category_delete_description()}
											confirm={m.action_delete()}
											fields={{ id: category.id }}
										/>
									</Item.Actions>
								{/if}
							</Item.Root>
						{/each}
					</Item.Group>
				{/if}
			</Card.Content>
		</Card.Root>
	</div>
</div>
