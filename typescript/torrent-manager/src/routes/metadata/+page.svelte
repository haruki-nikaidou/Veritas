<script lang="ts">
	import { IconCategory } from '@tabler/icons-svelte';
	import { categories as categoriesQuery, createCategory, deleteCategory, renameCategory } from '#lib/categories.remote.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const categories = $derived(await categoriesQuery());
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
							form={createCategory}
							label={m.category_create()}
							title={m.category_create()}
							submit={m.create()}
							success={() => m.category_created()}
							variant="default"
						>
							<Field.Field>
								<Field.FieldLabel for="create-name">{m.category_name()}</Field.FieldLabel>
								<Input
									id="create-name"
									{...createCategory.fields.name.as('text', '')}
									maxlength={64}
									required
									autocomplete="off"
								/>
							</Field.Field>
						</FormDialog>
					</Card.Action>
				{/if}
			</Card.Header>
			<Card.Content>
				{#if categories.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconCategory /></Empty.Media>
							<Empty.Title>{m.categories_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Item.Group class="gap-2">
						{#each categories as category (category.id)}
							{@const rename = renameCategory.for(category.id)}
							<Item.Root variant="outline" size="sm">
								<Item.Media variant="icon"><IconCategory /></Item.Media>
								<Item.Content>
									<Item.Title>{category.name}</Item.Title>
								</Item.Content>
								{#if data.can.manage}
									<Item.Actions>
										<FormDialog
											form={rename}
											label={m.action_rename()}
											title={m.category_rename()}
											submit={m.action_rename()}
											success={() => m.category_renamed()}
										>
											<Field.Field>
												<Field.FieldLabel for="rename-{category.id}">{m.category_name()}</Field.FieldLabel>
												<Input
													id="rename-{category.id}"
													{...rename.fields.name.as('text', category.name)}
													maxlength={64}
													required
													autocomplete="off"
												/>
											</Field.Field>
										</FormDialog>
										<ConfirmForm
											form={deleteCategory.for(category.id)}
											label={m.action_delete()}
											title={m.category_delete_title({ name: category.name })}
											description={m.category_delete_description()}
											confirm={m.action_delete()}
											success={() => m.category_deleted()}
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
