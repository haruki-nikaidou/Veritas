<script lang="ts">
	import { enhance } from '$app/forms';
	import {
		IconAffiliate,
		IconAlertTriangle,
		IconDownload,
		IconGauge,
		IconMinus,
		IconPlugConnected,
		IconPlus,
		IconWorld,
		type Icon
	} from '@tabler/icons-svelte';
	import type { Snippet } from 'svelte';
	import { submitAction } from '#lib/actions.js';
	import FormSelect from '#lib/components/form-select.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import * as Alert from '#lib/components/ui/alert/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Item from '#lib/components/ui/item/index.js';
	import { Switch } from '#lib/components/ui/switch/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { Textarea } from '#lib/components/ui/textarea/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { CHOICES, PREFERENCE_KINDS, type PreferenceName } from '#lib/preferences.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	const DONE = {
		preferences_saved: m.settings_saved,
		alt_speed: null,
		source_added: m.sources_added,
		source_removed: m.sources_removed
	};

	toastResults(
		() => form,
		(result) => DONE[result.done]?.() ?? null
	);

	type Tab = 'downloads' | 'connection' | 'speed' | 'bittorrent' | 'sources';

	const TABS: { value: Tab; label: () => string; icon: Icon }[] = [
		{ value: 'downloads', label: m.settings_tab_downloads, icon: IconDownload },
		{ value: 'connection', label: m.settings_tab_connection, icon: IconPlugConnected },
		{ value: 'speed', label: m.settings_tab_speed, icon: IconGauge },
		{ value: 'bittorrent', label: m.settings_tab_bittorrent, icon: IconAffiliate },
		{ value: 'sources', label: m.settings_sources, icon: IconWorld }
	];

	let tab = $state<Tab>('downloads');

	/** The bounds of a number field, as QbittorrentService checks them. */
	const BOUNDS: Partial<Record<string, { min: number; max?: number; step?: number }>> = {
		port: { min: 1, max: 65535 },
		count: { min: -1 },
		speed: { min: 0 },
		ratio: { min: 0, max: 9998, step: 0.01 },
		minutes: { min: 0, max: 525600 }
	};

	const CHOICE_LABELS: Record<string, () => string> = {
		ORIGINAL: m.content_layout_original,
		SUBFOLDER: m.content_layout_subfolder,
		NO_SUBFOLDER: m.content_layout_no_subfolder,
		TCP_AND_UTP: m.peer_protocol_tcp_and_utp,
		TCP: m.peer_protocol_tcp,
		UTP: m.peer_protocol_utp,
		PREFER: m.encryption_prefer,
		REQUIRE: m.encryption_require,
		DISABLE: m.encryption_disable,
		STOP: m.share_limit_stop,
		REMOVE: m.share_limit_remove,
		REMOVE_WITH_FILES: m.share_limit_remove_with_files,
		SUPER_SEEDING: m.share_limit_super_seeding
	};

	/** What a number field shows: KiB/s for a speed, and nothing for "unlimited". */
	function shown(name: PreferenceName): string {
		const value = data.preferences?.[name];
		if (typeof value !== 'number') return '';
		switch (PREFERENCE_KINDS[name]) {
			case 'speed':
				return value > 0 ? String(Math.round(value / 1024)) : '';
			case 'count':
				return value < 0 ? '' : String(value);
			default:
				return String(value);
		}
	}

	// Follows the page's data unless switched since.
	let altSpeed = $derived(data.altSpeedEnabled);
</script>

<!-- A field shows only for a preference qBittorrent reported, and is posted only then. -->
{#snippet toggle(name: PreferenceName, label: string, description?: string)}
	{@const value = data.preferences?.[name]}
	{#if typeof value === 'boolean'}
		<SwitchField {name} {label} {description} checked={value} />
	{/if}
{/snippet}

<!-- `flag`: a share limit, reported only while on, shows whenever its flag is reported. -->
{#snippet number(name: PreferenceName, label: string, hint?: string, flag?: PreferenceName)}
	{#if data.preferences?.[name] !== undefined || (flag !== undefined && data.preferences?.[flag] !== undefined)}
		{@const kind = PREFERENCE_KINDS[name]}
		<Field.Field>
			<Field.FieldLabel for="pref-{name}">{label}</Field.FieldLabel>
			<Input
				id="pref-{name}"
				{name}
				type="number"
				inputmode={kind === 'ratio' ? 'decimal' : 'numeric'}
				value={shown(name)}
				min={BOUNDS[kind]?.min}
				max={BOUNDS[kind]?.max}
				step={BOUNDS[kind]?.step ?? 1}
				placeholder={kind === 'count' || kind === 'speed' ? m.unlimited() : undefined}
				class="max-w-48"
			/>
			{#if hint}
				<Field.FieldDescription>{hint}</Field.FieldDescription>
			{/if}
		</Field.Field>
	{/if}
{/snippet}

{#snippet text(name: PreferenceName, label: string, hint?: string)}
	{@const value = data.preferences?.[name]}
	{#if typeof value === 'string'}
		<Field.Field>
			<Field.FieldLabel for="pref-{name}">{label}</Field.FieldLabel>
			{#if PREFERENCE_KINDS[name] === 'lines'}
				<Textarea id="pref-{name}" {name} {value} rows={5} spellcheck={false} class="font-mono" />
			{:else}
				<Input
					id="pref-{name}"
					{name}
					{value}
					required={name === 'save_path'}
					maxlength={4096}
					spellcheck={false}
					autocomplete="off"
					class="font-mono"
				/>
			{/if}
			{#if hint}
				<Field.FieldDescription>{hint}</Field.FieldDescription>
			{/if}
		</Field.Field>
	{/if}
{/snippet}

{#snippet choice(name: 'content_layout' | 'peer_protocol' | 'encryption' | 'share_limit_action', label: string)}
	{@const value = data.preferences?.[name]}
	{#if value !== undefined}
		<Field.Field>
			<Field.FieldLabel for="pref-{name}">{label}</Field.FieldLabel>
			<FormSelect
				id="pref-{name}"
				{name}
				items={CHOICES[name].map((choice) => ({ value: choice as string, label: CHOICE_LABELS[choice]() }))}
				{value}
				class="w-full max-w-72"
			/>
		</Field.Field>
	{/if}
{/snippet}

<!-- One tab of qBittorrent's preferences: saving it changes only the fields it shows. -->
{#snippet preferences(title: string, description: string, body: Snippet)}
	{#if data.preferences === null}
		<Alert.Root variant="destructive">
			<IconAlertTriangle />
			<Alert.Title>{m.settings_unavailable()}</Alert.Title>
			<Alert.Description>{data.unavailable}</Alert.Description>
		</Alert.Root>
	{:else}
		<form
			method="POST"
			action={formAction('setPreferences')}
			use:enhance={() =>
				({ update }) =>
					update({ reset: false })}
		>
			<Card.Root>
				<Card.Header>
					<Card.Title><h2>{title}</h2></Card.Title>
					<Card.Description>{description}</Card.Description>
				</Card.Header>
				<Card.Content>
					<Field.FieldGroup>{@render body()}</Field.FieldGroup>
				</Card.Content>
				<Card.Footer>
					<Button type="submit">{m.save()}</Button>
				</Card.Footer>
			</Card.Root>
		</form>
	{/if}
{/snippet}

{#snippet downloadsTab()}
	{@render text('save_path', m.pref_save_path())}
	{@render toggle('temp_path_enabled', m.pref_temp_path_enabled())}
	{@render text('temp_path', m.pref_temp_path(), m.pref_temp_path_hint())}
	<Field.FieldSeparator />
	{@render toggle('add_stopped', m.pref_add_stopped())}
	{@render toggle('add_to_top_of_queue', m.pref_add_to_top_of_queue())}
	{@render toggle('auto_tmm_enabled', m.pref_auto_tmm_enabled(), m.pref_auto_tmm_enabled_hint())}
	{@render choice('content_layout', m.pref_content_layout())}
	<Field.FieldSeparator />
	{@render toggle('preallocate_all', m.pref_preallocate_all())}
	{@render toggle('incomplete_files_ext', m.pref_incomplete_files_ext())}
{/snippet}

{#snippet connectionTab()}
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_listening()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render number('listen_port', m.pref_listen_port())}
			{@render toggle('upnp', m.pref_upnp())}
			{@render choice('peer_protocol', m.pref_peer_protocol())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_connection_limits()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render number('max_connections', m.pref_max_connections(), m.pref_unlimited_hint())}
			{@render number('max_connections_per_torrent', m.pref_max_connections_per_torrent())}
			{@render number('max_uploads', m.pref_max_uploads())}
			{@render number('max_uploads_per_torrent', m.pref_max_uploads_per_torrent())}
		</Field.FieldGroup>
	</Field.FieldSet>
{/snippet}

{#snippet speedTab()}
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_global_limits()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render number('download_limit', m.limits_download(), m.limits_hint())}
			{@render number('upload_limit', m.limits_upload())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_alt_limits()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render number('alt_download_limit', m.limits_download(), m.limits_hint())}
			{@render number('alt_upload_limit', m.limits_upload())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_limit_scope()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render toggle('limit_utp_rate', m.pref_limit_utp_rate())}
			{@render toggle('limit_tcp_overhead', m.pref_limit_tcp_overhead())}
			{@render toggle('limit_lan_peers', m.pref_limit_lan_peers())}
		</Field.FieldGroup>
	</Field.FieldSet>
{/snippet}

{#snippet bittorrentTab()}
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_privacy()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render toggle('dht', m.pref_dht())}
			{@render toggle('pex', m.pref_pex())}
			{@render toggle('lsd', m.pref_lsd())}
			{@render choice('encryption', m.pref_encryption())}
			{@render toggle('anonymous_mode', m.pref_anonymous_mode())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_queue()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render toggle('queueing_enabled', m.pref_queueing_enabled())}
			{@render number('max_active_downloads', m.pref_max_active_downloads(), m.pref_unlimited_hint())}
			{@render number('max_active_uploads', m.pref_max_active_uploads())}
			{@render number('max_active_torrents', m.pref_max_active_torrents())}
			{@render toggle('dont_count_slow_torrents', m.pref_dont_count_slow_torrents())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_share_limits()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render toggle('max_ratio_enabled', m.pref_max_ratio_enabled())}
			{@render number('max_ratio', m.pref_max_ratio(), undefined, 'max_ratio_enabled')}
			{@render toggle('max_seeding_time_enabled', m.pref_max_seeding_time_enabled())}
			{@render number('max_seeding_time_minutes', m.pref_max_seeding_time(), undefined, 'max_seeding_time_enabled')}
			{@render choice('share_limit_action', m.pref_share_limit_action())}
		</Field.FieldGroup>
	</Field.FieldSet>
	<Field.FieldSeparator />
	<Field.FieldSet>
		<Field.FieldLegend>{m.settings_section_trackers()}</Field.FieldLegend>
		<Field.FieldGroup>
			{@render toggle('add_trackers_enabled', m.pref_add_trackers_enabled())}
			{@render text('add_trackers', m.pref_add_trackers(), m.pref_add_trackers_hint())}
		</Field.FieldGroup>
	</Field.FieldSet>
{/snippet}

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-3xl flex-col gap-8 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_settings()}</h1>

		<Tabs.Root bind:value={tab} class="gap-6">
			<!-- Narrow screens show the tabs' icons only; the label stays for screen readers. -->
			<Tabs.List class="w-full">
				{#each TABS as entry (entry.value)}
					<Tabs.Trigger value={entry.value} title={entry.label()}>
						<entry.icon />
						<span class="max-sm:sr-only">{entry.label()}</span>
					</Tabs.Trigger>
				{/each}
			</Tabs.List>

			<Tabs.Content value="downloads">
				{@render preferences(m.settings_tab_downloads(), m.settings_downloads_description(), downloadsTab)}
			</Tabs.Content>

			<Tabs.Content value="connection">
				{@render preferences(m.settings_tab_connection(), m.settings_connection_description(), connectionTab)}
			</Tabs.Content>

			<Tabs.Content value="speed" class="flex flex-col gap-6">
				{#if data.preferences !== null}
					<Item.Root variant="outline">
						<Item.Media variant="icon"><IconGauge /></Item.Media>
						<Item.Content>
							<Item.Title><label for="alt-speed">{m.pref_alt_speed_now()}</label></Item.Title>
							<Item.Description>{m.pref_alt_speed_now_hint()}</Item.Description>
						</Item.Content>
						<Item.Actions>
							<Switch
								id="alt-speed"
								bind:checked={
									() => altSpeed,
									(enabled) => {
										altSpeed = enabled;
										void submitAction('setAltSpeed', [['value', String(enabled)]]);
									}
								}
							/>
						</Item.Actions>
					</Item.Root>
				{/if}
				{@render preferences(m.settings_tab_speed(), m.settings_speed_description(), speedTab)}
			</Tabs.Content>

			<Tabs.Content value="bittorrent">
				{@render preferences(m.settings_tab_bittorrent(), m.settings_bittorrent_description(), bittorrentTab)}
			</Tabs.Content>

			<Tabs.Content value="sources">
				<Card.Root>
					<Card.Header>
						<Card.Title><h2>{m.settings_sources()}</h2></Card.Title>
						<Card.Description>{m.settings_sources_description()}</Card.Description>
					</Card.Header>
					<Card.Content class="flex flex-col gap-4">
						{#if data.hosts.length === 0}
							<Empty.Root class="border border-dashed">
								<Empty.Header>
									<Empty.Media variant="icon"><IconWorld /></Empty.Media>
									<Empty.Title>{m.sources_none()}</Empty.Title>
								</Empty.Header>
							</Empty.Root>
						{:else}
							<Item.Group class="gap-2">
								{#each data.hosts as host (host)}
									<Item.Root variant="outline" size="sm">
										<Item.Media variant="icon"><IconWorld /></Item.Media>
										<Item.Content>
											<Item.Title class="font-mono">{host}</Item.Title>
										</Item.Content>
										<Item.Actions>
											<form method="POST" action={formAction('removeSource')} use:enhance>
												<input type="hidden" name="host" value={host} />
												<Button
													type="submit"
													variant="outline"
													size="icon-sm"
													aria-label={m.sources_remove({ host })}
													title={m.sources_remove({ host })}
												>
													<IconMinus />
												</Button>
											</form>
										</Item.Actions>
									</Item.Root>
								{/each}
							</Item.Group>
						{/if}
						<form method="POST" action={formAction('addSource')} use:enhance>
							<Field.Field>
								<Field.FieldLabel for="source-host">{m.sources_add()}</Field.FieldLabel>
								<div class="flex gap-2">
									<Input
										id="source-host"
										name="host"
										placeholder="nyaa.si"
										required
										maxlength={253}
										spellcheck={false}
										autocomplete="off"
										class="font-mono"
									/>
									<Button type="submit" size="icon" aria-label={m.sources_add()} title={m.sources_add()}>
										<IconPlus />
									</Button>
								</div>
								<Field.FieldDescription>{m.settings_sources_hint()}</Field.FieldDescription>
							</Field.Field>
						</form>
					</Card.Content>
				</Card.Root>
			</Tabs.Content>
		</Tabs.Root>
	</div>
</div>
