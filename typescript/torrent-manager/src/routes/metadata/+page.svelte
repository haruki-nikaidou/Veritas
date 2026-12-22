<script lang="ts">
	import { ContainedList, ContainedListItem, EmptyState, TextInput } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Category from 'carbon-icons-svelte/lib/Category.svelte';
	import { categories as categoriesQuery, createCategory, deleteCategory, renameCategory } from '#lib/categories.remote.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const categories = $derived(await categoriesQuery());
</script>

<div class="scroller">
	<div class="page">
		<h1>{m.nav_metadata()}</h1>

		<section>
			<div class="header">
				<div>
					<h2>{m.categories_title()}</h2>
					<p>{m.categories_description()}</p>
				</div>
				{#if data.can.manage}
					<FormDialog
						form={createCategory}
						label={m.category_create()}
						title={m.category_create()}
						submit={m.create()}
						success={() => m.category_created()}
						kind="primary"
						icon={Add}
					>
						<TextInput
							id="create-name"
							labelText={m.category_name()}
							{...createCategory.fields.name.as('text', '')}
							maxlength={64}
							required
							autocomplete="off"
						/>
					</FormDialog>
				{/if}
			</div>
			{#if categories.length === 0}
				<EmptyState size="sm" titleText={m.categories_none()}>
					<svelte:fragment slot="illustration"><Category size={32} /></svelte:fragment>
				</EmptyState>
			{:else}
				<ContainedList labelText={m.categories_title()} hideLabel>
					{#each categories as category (category.id)}
						{@const rename = renameCategory.for(category.id)}
						<ContainedListItem icon={Category}>
							<!-- Not in Carbon's `action` slot, which would lay the buttons over a long name. -->
							<div class="category">
								<span class="name">{category.name}</span>
								{#if data.can.manage}
									<div class="actions">
										<FormDialog
											form={rename}
											label={m.action_rename()}
											title={m.category_rename()}
											submit={m.action_rename()}
											success={() => m.category_renamed()}
											kind="ghost"
										>
											<TextInput
												id="rename-{category.id}"
												labelText={m.category_name()}
												{...rename.fields.name.as('text', category.name)}
												maxlength={64}
												required
												autocomplete="off"
											/>
										</FormDialog>
										<ConfirmForm
											form={deleteCategory.for(category.id)}
											label={m.action_delete()}
											title={m.category_delete_title({ name: category.name })}
											description={m.category_delete_description()}
											confirm={m.action_delete()}
											success={() => m.category_deleted()}
											kind="danger-ghost"
										/>
									</div>
								{/if}
							</div>
						</ContainedListItem>
					{/each}
				</ContainedList>
			{/if}
		</section>
	</div>
</div>

<style>
	.scroller {
		overflow-y: auto;
	}

	.page {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-07);
		width: 100%;
		max-width: 48rem;
		margin-inline: auto;
		padding: var(--cds-spacing-07) var(--cds-spacing-06);
	}

	h1 {
		font-size: var(--cds-heading-04-font-size);
		font-weight: var(--cds-heading-04-font-weight);
		line-height: var(--cds-heading-04-line-height);
	}

	section {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
		padding: var(--cds-spacing-05);
		background-color: var(--cds-layer);
	}

	.header {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.header p {
		margin-block-start: var(--cds-spacing-02);
		color: var(--cds-text-secondary);
	}

	/* Short of room for the name, the actions go to a line of their own. */
	.category {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--cds-spacing-05);
	}

	.name {
		flex: 1 1 8rem;
		min-width: 0;
		overflow-wrap: anywhere;
	}

	/* The block margin keeps a one-line item at Carbon's height: its padding makes room for the buttons. */
	.actions {
		display: flex;
		flex-shrink: 0;
		gap: var(--cds-spacing-02);
		margin-block: calc(-1 * var(--cds-spacing-03));
	}

	@media (max-width: 42rem) {
		.page {
			padding: var(--cds-spacing-05) var(--cds-spacing-04);
		}
	}
</style>
