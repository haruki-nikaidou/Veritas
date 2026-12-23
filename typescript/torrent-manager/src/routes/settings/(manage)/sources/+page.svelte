<script lang="ts">
	import { Button, ContainedList, ContainedListItem, EmptyState, TextInput } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Earth from 'carbon-icons-svelte/lib/Earth.svelte';
	import Subtract from 'carbon-icons-svelte/lib/Subtract.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SettingsTile from '#lib/components/settings-tile.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { addSource, knownSources, removeSource } from '#lib/settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';

	const hosts = $derived(await knownSources());

	toastForm(() => addSource, () => m.sources_added());
	toastForm(() => removeSource, () => m.sources_removed());
</script>

<PageTitle parts={[m.settings_sources(), m.nav_settings()]} />

<SettingsTile title={m.settings_sources()} description={m.settings_sources_description()}>
	{#if hosts.length === 0}
		<EmptyState size="sm" titleText={m.sources_none()}>
			<svelte:fragment slot="illustration"><Earth size={32} /></svelte:fragment>
		</EmptyState>
	{:else}
		<!-- One form for the list: each host's button submits that host. -->
		<form {...removeSource}>
			<ContainedList labelText={m.settings_sources()} hideLabel size="sm">
				{#each hosts as host (host)}
					<ContainedListItem icon={Earth}>
						<span class="host">{host}</span>
						<svelte:fragment slot="action">
							<Button
								{...removeSource.fields.host.as('submit', host)}
								kind="ghost"
								size="small"
								icon={Subtract}
								iconDescription={m.sources_remove({ host })}
								tooltipPosition="left"
							/>
						</svelte:fragment>
					</ContainedListItem>
				{/each}
			</ContainedList>
		</form>
	{/if}
	<form {...addSource} class="add-source">
		<div class="field">
			<TextInput
				id="source-host"
				labelText={m.sources_add()}
				helperText={m.settings_sources_hint()}
				{...addSource.fields.host.as('text', '')}
				placeholder="nyaa.si"
				required
				maxlength={253}
				spellcheck={false}
				autocomplete="off"
			/>
		</div>
		<Button type="submit" icon={Add} iconDescription={m.sources_add()} />
	</form>
</SettingsTile>

<style>
	.field :global(input),
	.host {
		font-family: var(--cds-code-01-font-family);
	}

	.add-source {
		display: flex;
		align-items: flex-start;
		gap: var(--cds-spacing-03);
	}

	/* The button lines up with the field, below its label. */
	.add-source > :global(.bx--btn) {
		margin-block-start: 1.5rem;
	}

	.field {
		flex: 1;
		min-width: 0;
	}
</style>
