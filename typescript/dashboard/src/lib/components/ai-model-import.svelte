<script lang="ts">
	import {
		Button,
		Checkbox,
		ComposedModal,
		DataTable,
		InlineNotification,
		ModalBody,
		ModalFooter,
		ModalHeader,
		SkeletonText,
		Stack,
		Tag,
		Text,
		TextInput,
		Toggle
	} from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import DocumentImport from 'carbon-icons-svelte/lib/DocumentImport.svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { importModels, scanModels, type ModelCandidate } from '#lib/ai-models.remote.js';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { formatPrice } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * A button that opens the models provider `providerId` lists, asked of
	 * the provider as the dialog opens, and adds the checked ones through
	 * `importModels`. Each name is led by a prefix, the vendor's name unless
	 * changed, so a model several providers offer can be told apart.
	 */
	let { providerId, vendor }: { providerId: string; vendor: string } = $props();

	const importer = $derived(importModels.for(providerId));

	let open = $state(false);
	/** Whether the form was submitted since the dialog opened: only then are its issues this opening's. */
	let tried = $state(false);
	let search = $state('');
	let prefix = $state('');
	const selected = new SvelteSet<string>();

	toastForm(
		() => importer,
		(result) => m.ai_models_imported({ count: result.count }),
		{ failures: false }
	);

	/** A fresh dialog: nothing checked, the vendor's prefix. */
	function reset() {
		tried = false;
		search = '';
		prefix = `${vendor}: `;
		selected.clear();
	}

	/** Whether `candidate`'s name or model ID holds `query`, ignoring case. */
	function matches(candidate: ModelCandidate, query: string): boolean {
		const needle = query.trim().toLowerCase();
		return (
			needle === '' ||
			candidate.model.toLowerCase().includes(needle) ||
			candidate.displayName.toLowerCase().includes(needle)
		);
	}

	/** Check or uncheck every model of `candidates`. */
	function check(candidates: ModelCandidate[], checked: boolean) {
		for (const candidate of candidates) {
			if (checked) selected.add(candidate.model);
			else selected.delete(candidate.model);
		}
	}

	/** Whether the checkbox a change event came from is checked now. */
	function checkedOf(event: Event): boolean {
		return (event.target as HTMLInputElement).checked;
	}

	const id = $derived(`import-models-${providerId}`);

	const headers: DataTableHeader<ModelCandidate & { id: string }>[] = $derived([
		{ key: 'select', value: m.ai_model_import_select_all(), sort: false, width: '3rem' },
		{ key: 'displayName', value: m.ai_model_display_name() },
		{ key: 'input', value: m.ai_model_price_input(), sort: false, columnAlign: 'end' },
		{ key: 'output', value: m.ai_model_price_output(), sort: false, columnAlign: 'end' }
	]);
</script>

<Button
	kind="tertiary"
	size="small"
	icon={DocumentImport}
	onclick={() => {
		reset();
		open = true;
	}}
>
	{m.ai_model_import()}
</Button>
<ComposedModal bind:open lazy size="lg">
	<form
		{...importer.enhance(async ({ submit }) => {
			tried = true;
			if (await submit()) open = false;
		})}
	>
		<ModalHeader title={m.ai_model_import_title({ provider: vendor })} iconDescription={m.dialog_close()} />
		<ModalBody hasForm>
			<Stack gap={6}>
				<p>{m.ai_model_import_description()}</p>
				<FormAlert issues={tried ? importer.fields.allIssues() : undefined} />
				{#each selected as model (model)}
					<input type="hidden" name={importer.fields.models.as('checkbox', model).name} value={model} />
				{/each}
				<!-- Only while open: each opening asks the provider afresh. -->
				{#if open}
					<svelte:boundary>
						{@const candidates = await scanModels(providerId)}
						{@const shown = candidates.filter((candidate) => matches(candidate, search))}
						{@const selectable = shown.filter((candidate) => !candidate.added)}
						{@const checkedCount = selectable.filter((candidate) => selected.has(candidate.model)).length}
						{@const example = candidates.find((candidate) => selected.has(candidate.model)) ?? candidates[0]}
						<Stack gap={6}>
							<TextInput
								id="{id}-prefix"
								name={importer.fields.display_name_prefix.as('text').name}
								labelText={m.ai_model_import_prefix()}
								helperText={example
									? `${m.ai_model_import_prefix_hint()} ${m.ai_model_import_prefix_example({ name: `${prefix}${example.displayName}`.trim() })}`
									: m.ai_model_import_prefix_hint()}
								autocomplete="off"
								spellcheck="false"
								bind:value={prefix}
							/>
							<!-- No on/off text beside the switch: the label and hint say what it does. -->
							<Toggle
								id="{id}-enabled"
								name={importer.fields.enabled.as('checkbox').name}
								toggled
								labelText={m.ai_model_import_enabled()}
								helperText={m.ai_model_import_enabled_hint()}
								labelA=""
								labelB=""
							/>
							{#if candidates.length === 0}
								<Text color="secondary">{m.ai_model_import_none()}</Text>
							{:else}
								<TextInput
									id="{id}-search"
									type="search"
									labelText={m.ai_model_import_search()}
									placeholder={m.ai_model_import_search_placeholder()}
									autocomplete="off"
									spellcheck="false"
									bind:value={search}
									onkeydown={(event: KeyboardEvent) => {
										if (event.key === 'Enter') event.preventDefault();
									}}
								/>
								<Stack gap={3}>
									<div class="scroll">
										<DataTable
											{headers}
											rows={shown.map((candidate) => ({ ...candidate, id: candidate.model }))}
											size="short"
										>
											<svelte:fragment slot="cellHeader" let:header>
												{#if header.key === 'select'}
													<!-- The native change, not `check`: that one also fires when `checked` follows the rows. -->
													<Checkbox
														aria-label={m.ai_model_import_select_all()}
														checked={selectable.length > 0 && checkedCount === selectable.length}
														indeterminate={checkedCount > 0 && checkedCount < selectable.length}
														disabled={selectable.length === 0}
														on:change={(event) => check(selectable, checkedOf(event))}
													/>
												{:else}
													{header.value}
												{/if}
											</svelte:fragment>
											<svelte:fragment slot="cell" let:row let:cell>
												{#if cell.key === 'select'}
													<Checkbox
														id="{id}-{row.model}"
														aria-label={row.displayName}
														checked={row.added || selected.has(row.model)}
														disabled={row.added}
														on:change={(event) => check([row], checkedOf(event))}
													/>
												{:else if cell.key === 'displayName'}
													<label for="{id}-{row.model}" class="candidate">
														<span class="tags">
															<span class="name">{row.displayName}</span>
															{#if row.added}
																<Tag size="sm" type="gray">{m.ai_model_import_added()}</Tag>
															{/if}
															{#if row.prices === null}
																<Tag size="sm" type="outline">{m.ai_model_import_unpriced()}</Tag>
															{/if}
															{#if row.deprecated}
																<Tag size="sm" type="red">{m.ai_model_import_deprecated()}</Tag>
															{/if}
														</span>
														<code>{row.model}</code>
													</label>
												{:else if cell.key === 'input'}
													<span class="num">{row.prices ? formatPrice(BigInt(row.prices.inputPrice)) : '—'}</span>
												{:else if cell.key === 'output'}
													<span class="num">{row.prices ? formatPrice(BigInt(row.prices.outputPrice)) : '—'}</span>
												{/if}
											</svelte:fragment>
										</DataTable>
										{#if shown.length === 0}
											<p class="no-match">{m.ai_model_import_no_match()}</p>
										{/if}
									</div>
									<Text type="helper-text-01" color="helper">{m.ai_model_price_hint()}</Text>
								</Stack>
							{/if}
						</Stack>

						{#snippet pending()}
							<SkeletonText paragraph lines={3} width="100%" />
						{/snippet}

						{#snippet failed()}
							<InlineNotification kind="error" lowContrast hideCloseButton title={m.ai_model_scan_failed()} />
						{/snippet}
					</svelte:boundary>
				{/if}
			</Stack>
		</ModalBody>
		<ModalFooter>
			<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
			<Button type="submit" disabled={selected.size === 0}>
				{m.ai_model_import_submit({ count: selected.size })}
			</Button>
		</ModalFooter>
	</form>
</ComposedModal>

<style>
	/* The modal lays out its header, body and footer as its own grid rows. */
	form {
		display: contents;
	}

	.scroll {
		max-height: 20rem;
		overflow-y: auto;
		border: 1px solid var(--cds-border-subtle);
	}

	.candidate {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
		padding-block: var(--cds-spacing-03);
	}

	.tags {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
		color: var(--cds-text-secondary);
		overflow-wrap: anywhere;
	}

	.num {
		font-variant-numeric: tabular-nums;
	}

	.no-match {
		padding: var(--cds-spacing-05);
		color: var(--cds-text-secondary);
	}
</style>
