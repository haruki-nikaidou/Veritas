<script lang="ts">
	import { IconAlertCircle } from '@tabler/icons-svelte';
	import { SvelteSet } from 'svelte/reactivity';
	import { importModels, scanModels, type ModelCandidate } from '#lib/ai-models.remote.js';
	import FormAlert from '#lib/components/form-alert.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import { Checkbox } from '#lib/components/ui/checkbox/index.js';
	import * as Dialog from '#lib/components/ui/dialog/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Skeleton } from '#lib/components/ui/skeleton/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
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

	const id = $derived(`import-models-${providerId}`);
</script>

<Dialog.Root bind:open onOpenChange={(next) => next && reset()}>
	<Dialog.Trigger>
		{#snippet child({ props })}
			<Button {...props} variant="outline" size="sm">{m.ai_model_import()}</Button>
		{/snippet}
	</Dialog.Trigger>
	<Dialog.Content class="sm:max-w-3xl">
		<form
			{...importer.enhance(async ({ submit }) => {
				tried = true;
				if (await submit()) open = false;
			})}
			class="flex min-w-0 flex-col gap-6"
		>
			<Dialog.Header>
				<Dialog.Title>{m.ai_model_import_title({ provider: vendor })}</Dialog.Title>
				<Dialog.Description>{m.ai_model_import_description()}</Dialog.Description>
			</Dialog.Header>
			<FormAlert issues={tried ? importer.fields.allIssues() : undefined} />
			{#each selected as model (model)}
				<input type="hidden" name={importer.fields.models.as('checkbox', model).name} value={model} />
			{/each}
			<svelte:boundary>
				{@const candidates = await scanModels(providerId)}
				{@const shown = candidates.filter((candidate) => matches(candidate, search))}
				{@const selectable = shown.filter((candidate) => !candidate.added)}
				{@const checkedCount = selectable.filter((candidate) => selected.has(candidate.model)).length}
				{@const example = candidates.find((candidate) => selected.has(candidate.model)) ?? candidates[0]}
				<Field.FieldGroup>
					<Field.Field>
						<Field.FieldLabel for="{id}-prefix">{m.ai_model_import_prefix()}</Field.FieldLabel>
						<Input
							id="{id}-prefix"
							name={importer.fields.display_name_prefix.as('text').name}
							autocomplete="off"
							spellcheck="false"
							bind:value={prefix}
						/>
						<Field.FieldDescription>
							{m.ai_model_import_prefix_hint()}
							{#if example}
								{m.ai_model_import_prefix_example({ name: `${prefix}${example.displayName}`.trim() })}
							{/if}
						</Field.FieldDescription>
					</Field.Field>
					<Field.Field orientation="horizontal">
						<Switch id="{id}-enabled" name={importer.fields.enabled.as('checkbox').name} checked />
						<Field.FieldContent>
							<Field.FieldLabel for="{id}-enabled">{m.ai_model_import_enabled()}</Field.FieldLabel>
							<Field.FieldDescription>{m.ai_model_import_enabled_hint()}</Field.FieldDescription>
						</Field.FieldContent>
					</Field.Field>
					{#if candidates.length === 0}
						<p class="text-sm text-muted-foreground">{m.ai_model_import_none()}</p>
					{:else}
						<Field.Field>
							<Field.FieldLabel for="{id}-search">{m.ai_model_import_search()}</Field.FieldLabel>
							<Input
								id="{id}-search"
								type="search"
								autocomplete="off"
								spellcheck="false"
								placeholder={m.ai_model_import_search_placeholder()}
								bind:value={search}
								onkeydown={(event) => {
									if (event.key === 'Enter') event.preventDefault();
								}}
							/>
						</Field.Field>
						<div class="max-h-80 overflow-y-auto rounded-md border">
							<Table.Root>
								<Table.Header>
									<Table.Row>
										<Table.Head class="w-10">
											<Checkbox
												aria-label={m.ai_model_import_select_all()}
												checked={selectable.length > 0 && checkedCount === selectable.length}
												indeterminate={checkedCount > 0 && checkedCount < selectable.length}
												disabled={selectable.length === 0}
												onCheckedChange={(checked) => check(selectable, checked)}
											/>
										</Table.Head>
										<Table.Head>{m.ai_model_display_name()}</Table.Head>
										<Table.Head class="text-end">{m.ai_model_price_input()}</Table.Head>
										<Table.Head class="text-end">{m.ai_model_price_output()}</Table.Head>
									</Table.Row>
								</Table.Header>
								<Table.Body>
									{#each shown as candidate (candidate.model)}
										<Table.Row>
											<Table.Cell>
												<Checkbox
													id="{id}-{candidate.model}"
													aria-label={candidate.displayName}
													checked={candidate.added || selected.has(candidate.model)}
													disabled={candidate.added}
													onCheckedChange={(checked) => check([candidate], checked)}
												/>
											</Table.Cell>
											<Table.Cell>
												<label for="{id}-{candidate.model}" class="flex flex-col gap-1">
													<span class="flex flex-wrap items-center gap-2">
														<span class="font-medium">{candidate.displayName}</span>
														{#if candidate.added}
															<Badge variant="secondary">{m.ai_model_import_added()}</Badge>
														{/if}
														{#if candidate.prices === null}
															<Badge variant="outline">{m.ai_model_import_unpriced()}</Badge>
														{/if}
														{#if candidate.deprecated}
															<Badge variant="destructive">{m.ai_model_import_deprecated()}</Badge>
														{/if}
													</span>
													<code class="text-xs text-muted-foreground">{candidate.model}</code>
												</label>
											</Table.Cell>
											<Table.Cell class="text-end tabular-nums">
												{candidate.prices ? formatPrice(BigInt(candidate.prices.inputPrice)) : '—'}
											</Table.Cell>
											<Table.Cell class="text-end tabular-nums">
												{candidate.prices ? formatPrice(BigInt(candidate.prices.outputPrice)) : '—'}
											</Table.Cell>
										</Table.Row>
									{:else}
										<Table.Row>
											<Table.Cell colspan={4} class="text-muted-foreground">
												{m.ai_model_import_no_match()}
											</Table.Cell>
										</Table.Row>
									{/each}
								</Table.Body>
							</Table.Root>
						</div>
						<Field.FieldDescription>{m.ai_model_price_hint()}</Field.FieldDescription>
					{/if}
				</Field.FieldGroup>

				{#snippet pending()}
					<div class="flex flex-col gap-2">
						<Skeleton class="h-9 w-full" />
						<Skeleton class="h-9 w-full" />
						<Skeleton class="h-9 w-full" />
					</div>
				{/snippet}

				{#snippet failed()}
					<Alert.Root variant="destructive">
						<IconAlertCircle />
						<Alert.Description>{m.ai_model_scan_failed()}</Alert.Description>
					</Alert.Root>
				{/snippet}
			</svelte:boundary>
			<Dialog.Footer>
				<Button type="submit" disabled={selected.size === 0}>
					{m.ai_model_import_submit({ count: selected.size })}
				</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>
