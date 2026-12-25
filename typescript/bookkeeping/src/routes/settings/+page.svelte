<script lang="ts">
	import {
		Button,
		Table,
		TableBody,
		TableCell,
		TableHead,
		TableHeader,
		TableRow,
		Tag,
		Text,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import FormCombobox from '#lib/components/form-combobox.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { createCurrency, currencySettings, deleteCurrency, setBase, setRate } from '#lib/settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const data = $derived(await currencySettings());

	toastForm(() => createCurrency, () => m.done_currency_created());

	const base = $derived(data.currencies.find((c) => c.isBase));
	const first = $derived(data.currencies.length === 0);
	const codes = $derived(
		data.codes.filter((code) => !data.currencies.some((c) => c.code === code)).map((code) => ({ value: code, label: code }))
	);
	let code = $state('');
</script>

<PageTitle parts={[m.nav_settings()]} />

<Page size="md">
	<Text tag="h1" type="heading-05">{m.nav_settings()}</Text>
	<Tile>
		<div class="card">
			<div class="heading">
				<Text tag="h2" type="heading-03">{m.settings_currencies()}</Text>
				<Text type="body-compact-01" color="secondary">{m.settings_currencies_description()}</Text>
			</div>
			{#if data.currencies.length > 0}
				<div class="currencies">
					<Table size="medium">
						<TableHead>
							<TableRow>
								<TableHeader>{m.settings_code()}</TableHeader>
								<TableHeader>{m.settings_rate()}</TableHeader>
								<TableHeader><span class="bx--visually-hidden">{m.actions()}</span></TableHeader>
							</TableRow>
						</TableHead>
						<TableBody>
							{#each data.currencies as currency (currency.code)}
								{@const rate = setRate.for(currency.code)}
								<TableRow>
									<TableCell>
										<span class="code">
											<Text tag="span" type="code-02">{currency.code}</Text>
											{#if currency.isBase}<Tag type="gray" size="sm">{m.settings_base()}</Tag>{/if}
										</span>
									</TableCell>
									<TableCell class="rate">
										{#if currency.isBase}—{:else}1 {currency.code} = {currency.rate} {base?.code}{/if}
									</TableCell>
									<TableCell>
										<div class="actions">
											{#if !currency.isBase}
												<FormDialog
													form={rate}
													label={m.settings_set_rate()}
													title={m.settings_set_rate_title({ code: currency.code })}
													submit={m.save()}
													success={() => m.done_rate_set()}
												>
													<TextInput
														id="rate-{currency.code}"
														{...rate.fields.rate.as('text', currency.rate)}
														labelText={m.settings_rate_in({ base: base?.code ?? '' })}
														inputmode="decimal"
														required
													/>
												</FormDialog>
												<ConfirmForm
													form={setBase.for(currency.code)}
													label={m.settings_make_base()}
													title={m.settings_make_base_title({ code: currency.code })}
													description={m.settings_make_base_description()}
													confirm={m.settings_make_base()}
													kind="tertiary"
													success={() => m.done_base_set()}
												/>
											{/if}
											<ConfirmForm
												form={deleteCurrency.for(currency.code)}
												label={m.delete()}
												title={m.settings_delete_title({ code: currency.code })}
												description={m.settings_delete_description()}
												confirm={m.delete()}
												success={() => m.done_currency_deleted()}
											/>
										</div>
									</TableCell>
								</TableRow>
							{/each}
						</TableBody>
					</Table>
				</div>
			{/if}
			<form {...createCurrency} class="create">
				<input {...createCurrency.fields.first.as('hidden', String(first))} />
				<div class="fields">
					<div class="code-field">
						<FormCombobox
							id="new-code"
							name={createCurrency.fields.code.as('text').name}
							label={m.settings_code()}
							items={codes}
							bind:value={code}
							required
						/>
					</div>
					{#if !first}
						<div class="rate-field">
							<TextInput
								id="new-rate"
								{...createCurrency.fields.rate.as('text')}
								labelText={m.settings_rate_in({ base: base?.code ?? '' })}
								inputmode="decimal"
								required
								autocomplete="off"
							/>
						</div>
					{/if}
					<Button type="submit" size="field" icon={Add}>{m.settings_add_currency()}</Button>
				</div>
				{#if first}
					<Text type="helper-text-01" color="secondary">{m.settings_first_hint()}</Text>
				{/if}
			</form>
		</div>
	</Tile>
</Page>

<style>
	.card,
	.create {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.create {
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	/* Positioned, as every scroller under the app frame: it holds what Carbon hides in its table. */
	.currencies {
		position: relative;
		overflow-x: auto;
	}

	.currencies :global(.rate) {
		font-variant-numeric: tabular-nums;
	}

	.code,
	.actions,
	.fields {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.actions {
		justify-content: flex-end;
	}

	.fields {
		align-items: flex-end;
	}

	.code-field {
		inline-size: 9rem;
	}

	.rate-field {
		inline-size: 12rem;
	}
</style>
