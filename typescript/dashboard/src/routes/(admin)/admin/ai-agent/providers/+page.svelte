<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import {
		Button,
		DataTable,
		EmptyState,
		FormGroup,
		FormHelperText,
		PasswordInput,
		Stack,
		Tag,
		Text,
		TextInput,
		Tile,
		Toggle
	} from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import AiGenerate from 'carbon-icons-svelte/lib/AiGenerate.svelte';
	import { formatDate } from '#lib/admin.js';
	import {
		aiProviders,
		aiVendors,
		createModel,
		createProvider,
		deleteMemoryBackend,
		deleteModel,
		deleteProvider,
		memoryBackend,
		setMemoryBackend,
		updateModel,
		updateProvider
	} from '#lib/ai-agent.remote.js';
	import AiModelImport from '#lib/components/ai-model-import.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { formatPrice, microToUsdInput } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	type Provider = Awaited<ReturnType<typeof aiProviders>>[number];
	type Model = Provider['models'][number];

	/** The fields a provider's base URL and API key are entered in. */
	type ProviderFields = { base_url: RemoteFormField<string>; _api_key: RemoteFormField<string> };
	/** The fields a model's name, prices and state are entered in. */
	type ModelFields = {
		display_name: RemoteFormField<string>;
		price_input: RemoteFormField<string>;
		price_output: RemoteFormField<string>;
		price_cached_input: RemoteFormField<string>;
		price_cache_write: RemoteFormField<string>;
		enabled: RemoteFormField<boolean>;
	};

	const [vendors, memory] = $derived(await Promise.all([aiVendors(), memoryBackend()]));

	toastForm(
		() => setMemoryBackend,
		() => m.ai_memory_saved()
	);

	const PRICES = [
		{ name: 'price_input', key: 'inputPrice', label: m.ai_model_price_input },
		{ name: 'price_output', key: 'outputPrice', label: m.ai_model_price_output },
		{ name: 'price_cached_input', key: 'cachedInputPrice', label: m.ai_model_price_cached_input },
		{ name: 'price_cache_write', key: 'cacheWritePrice', label: m.ai_model_price_cache_write }
	] as const;

	const PRICE_KEYS: ReadonlySet<string> = new Set(PRICES.map((price) => price.key));

	const modelHeaders: DataTableHeader<Model>[] = $derived([
		{ key: 'displayName', value: m.ai_model_display_name() },
		{ key: 'model', value: m.ai_model_id() },
		{ key: 'enabled', value: m.upstream_state() },
		...PRICES.map((price) => ({ key: price.key, value: price.label(), columnAlign: 'end' as const })),
		{ key: 'actions', empty: true, value: m.actions() }
	]);
</script>

<PageTitle parts={[m.ai_nav_providers(), m.admin_ai_agent()]} />

{#snippet providerFields(id: string, fields: ProviderFields, provider?: Provider)}
	<TextInput
		id="{id}-base-url"
		{...fields.base_url.as('url', provider?.baseUrl ?? '')}
		labelText={m.ai_provider_base_url()}
		helperText={m.ai_provider_base_url_hint()}
		placeholder="https://"
	/>
	<PasswordInput
		id="{id}-api-key"
		{...fields._api_key.as('password')}
		labelText={m.ai_provider_api_key()}
		helperText={provider !== undefined ? m.ai_provider_api_key_keep() : ''}
		showPasswordLabel={m.password_show()}
		hidePasswordLabel={m.password_hide()}
		autocomplete="off"
		required={provider === undefined}
	/>
{/snippet}

{#snippet modelFields(id: string, fields: ModelFields, model?: Model)}
	<TextInput
		id="{id}-display-name"
		{...fields.display_name.as('text', model?.displayName ?? '')}
		labelText={m.ai_model_display_name()}
		required
	/>
	<FormGroup legendText={m.ai_model_prices()} noMargin>
		<Stack gap={5}>
			<FormHelperText>{m.ai_model_price_hint()}</FormHelperText>
			<div class="pair">
				{#each PRICES as price (price.name)}
					<TextInput
						id="{id}-{price.name}"
						{...fields[price.name].as('text', model === undefined ? '0' : microToUsdInput(BigInt(model[price.key])))}
						labelText={price.label()}
						inputmode="decimal"
						pattern={'\\d+(\\.\\d{1,6})?'}
						required
					/>
				{/each}
			</div>
		</Stack>
	</FormGroup>
	<!-- No on/off text beside the switch: the label and hint say what it does. -->
	<Toggle
		id="{id}-enabled"
		name={fields.enabled.as('checkbox').name}
		toggled={model?.enabled ?? true}
		labelText={m.ai_model_enabled()}
		helperText={m.ai_model_enabled_hint()}
		labelA=""
		labelB=""
	/>
{/snippet}

<Stack gap={9}>
	<Stack gap={2}>
		<Text tag="h2" type="heading-03">{m.ai_nav_providers()}</Text>
		<Text color="secondary">{m.ai_providers_page_description()}</Text>
	</Stack>

	<Stack tag="section" gap={5}>
		<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="center" gap={5}>
			<Stack gap={2}>
				<Text tag="h3" type="heading-02">{m.ai_providers_title()}</Text>
				<Text type="body-compact-01" color="secondary">{m.ai_providers_description()}</Text>
			</Stack>
			<FormDialog
				form={createProvider}
				label={m.ai_provider_create()}
				title={m.ai_provider_create()}
				submit={m.ai_provider_create_submit()}
				success={() => m.ai_provider_created()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<FormSelect
					id="create-provider-vendor"
					name={createProvider.fields.vendor.as('text').name}
					labelText={m.ai_provider_vendor()}
					required
					items={vendors.map((vendor) => ({ value: vendor, label: vendor }))}
				/>
				{@render providerFields('create-provider', createProvider.fields)}
			</FormDialog>
		</Stack>

		<Deferred value={aiProviders()}>
			{#snippet children(providers)}
				{#if providers.length === 0}
					<EmptyState size="sm" titleText={m.ai_providers_none()}>
						<svelte:fragment slot="illustration"><AiGenerate size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<Stack gap={5}>
						{#each providers as provider (provider.id)}
							{@const addModel = createModel.for(provider.id)}
							{@const editProvider = updateProvider.for(provider.id)}
							<Tile>
								<Stack gap={5}>
									<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="start" gap={5}>
										<Stack gap={2}>
											<Text tag="h4" type="heading-compact-02">{provider.vendor}</Text>
											<Text type="body-compact-01" color="secondary" wrap="break-word">
												{provider.baseUrl ?? m.ai_provider_default_url()}
												{#if provider.createdAt}
													· {m.ai_provider_created_on({ date: formatDate(provider.createdAt) })}
												{/if}
											</Text>
										</Stack>
										<Stack orientation="horizontal" wrap="wrap" gap={3}>
											<AiModelImport providerId={provider.id} vendor={provider.vendor} />
											<FormDialog
												form={addModel}
												label={m.ai_model_create()}
												title={m.ai_model_create_title({ provider: provider.vendor })}
												submit={m.ai_model_create_submit()}
												success={() => m.ai_model_created()}
												icon={Add}
											>
												<TextInput
													id="create-model-{provider.id}-model"
													{...addModel.fields.model.as('text')}
													labelText={m.ai_model_id()}
													helperText={m.ai_model_id_hint()}
													autocomplete="off"
													spellcheck="false"
													required
												/>
												{@render modelFields(`create-model-${provider.id}`, addModel.fields)}
											</FormDialog>
											<FormDialog
												form={editProvider}
												label={m.upstream_edit()}
												title={m.ai_provider_edit_title({ provider: provider.vendor })}
												submit={m.save()}
												success={() => m.ai_provider_updated()}
												kind="ghost"
											>
												{@render providerFields(`edit-provider-${provider.id}`, editProvider.fields, provider)}
											</FormDialog>
											<ConfirmForm
												form={deleteProvider.for(provider.id)}
												label={m.upstream_delete()}
												title={m.ai_provider_delete_title({ provider: provider.vendor })}
												description={m.ai_provider_delete_description()}
												success={() => m.ai_provider_deleted()}
												kind="danger-ghost"
											/>
										</Stack>
									</Stack>
									{#if provider.models.length === 0}
										<Text type="body-compact-01" color="secondary">{m.ai_model_none()}</Text>
									{:else}
										<Stack gap={3}>
											<DataTable headers={modelHeaders} rows={provider.models} size="short">
												<svelte:fragment slot="cell" let:row let:cell>
													{#if cell.key === 'displayName'}
														<span class="name">{row.displayName}</span>
													{:else if cell.key === 'model'}
														<code>{row.model}</code>
													{:else if cell.key === 'enabled'}
														{#if row.enabled}
															<Tag size="sm" type="green">{m.upstream_state_enabled()}</Tag>
														{:else}
															<Tag size="sm" type="outline">{m.upstream_state_disabled()}</Tag>
														{/if}
													{:else if PRICE_KEYS.has(cell.key)}
														<span class="num">{formatPrice(BigInt(cell.value))}</span>
													{:else if cell.key === 'actions'}
														{@const editModel = updateModel.for(row.id)}
														<Stack orientation="horizontal" justify="end" gap={3}>
															<FormDialog
																form={editModel}
																label={m.upstream_edit()}
																title={m.ai_model_edit_title({ model: row.displayName })}
																submit={m.save()}
																success={() => m.ai_model_updated()}
																kind="ghost"
															>
																{@render modelFields(`edit-model-${row.id}`, editModel.fields, row)}
															</FormDialog>
															<ConfirmForm
																form={deleteModel.for(row.id)}
																label={m.upstream_delete()}
																title={m.ai_model_delete_title({ model: row.displayName })}
																description={m.ai_model_delete_description()}
																success={() => m.ai_model_deleted()}
																kind="danger-ghost"
															/>
														</Stack>
													{/if}
												</svelte:fragment>
											</DataTable>
											<Text type="helper-text-01" color="helper">{m.ai_model_price_hint()}</Text>
										</Stack>
									{/if}
								</Stack>
							</Tile>
						{/each}
					</Stack>
				{/if}
			{/snippet}
		</Deferred>
	</Stack>

	<Stack tag="section" gap={5}>
		<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="center" gap={5}>
			<Stack gap={2}>
				<Stack orientation="horizontal" wrap="wrap" align="center" gap={3}>
					<Text tag="h3" type="heading-02">{m.ai_memory_title()}</Text>
					{#if memory.configured}
						<Tag size="sm" type="green">{m.ai_memory_on()}</Tag>
					{:else}
						<Tag size="sm" type="outline">{m.ai_memory_off()}</Tag>
					{/if}
				</Stack>
				<Text type="body-compact-01" color="secondary">{m.ai_memory_hint()}</Text>
			</Stack>
			{#if memory.configured}
				<ConfirmForm
					form={deleteMemoryBackend}
					label={m.ai_memory_delete()}
					title={m.ai_memory_delete_title()}
					description={m.ai_memory_delete_description()}
					success={() => m.ai_memory_deleted()}
					size="field"
				/>
			{/if}
		</Stack>
		<form {...setMemoryBackend.enhance(keepValues)}>
			<Stack gap={6}>
				<TextInput
					id="memory-base-url"
					{...setMemoryBackend.fields.base_url.as('url', memory.baseUrl)}
					labelText={m.ai_memory_base_url()}
					placeholder="https://"
					required
				/>
				<PasswordInput
					id="memory-api-key"
					{...setMemoryBackend.fields._api_key.as('password')}
					labelText={m.ai_provider_api_key()}
					helperText={memory.hasApiKey ? m.ai_provider_api_key_keep() : m.ai_memory_api_key_hint()}
					showPasswordLabel={m.password_show()}
					hidePasswordLabel={m.password_hide()}
					autocomplete="off"
				/>
				<TextInput
					id="memory-bank-prefix"
					{...setMemoryBackend.fields.bank_prefix.as('text', memory.bankPrefix || 'veritas')}
					labelText={m.ai_memory_bank_prefix()}
					helperText={m.ai_memory_bank_prefix_hint()}
					pattern={'[a-z0-9\\-]{1,32}'}
					autocapitalize="none"
					spellcheck="false"
					required
				/>
				<div>
					<Button type="submit">{m.save()}</Button>
				</div>
			</Stack>
		</form>
	</Stack>
</Stack>

<style>
	.pair {
		display: grid;
		gap: var(--cds-spacing-05);
		grid-template-columns: minmax(0, 1fr);
	}

	@media (min-width: 42rem) {
		.pair {
			grid-template-columns: repeat(2, minmax(0, 1fr));
		}
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	code {
		font-family: var(--cds-code-01-font-family);
		font-size: var(--cds-code-01-font-size);
	}

	.num {
		font-variant-numeric: tabular-nums;
	}
</style>
