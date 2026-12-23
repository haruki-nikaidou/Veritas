<script lang="ts">
	import { Button, FormGroup, InlineNotification, Stack, TextArea, TextInput, Tile, Toggle } from 'carbon-components-svelte';
	import Meter from 'carbon-icons-svelte/lib/Meter.svelte';
	import type { Snippet } from 'svelte';
	import { runCommand } from '#lib/actions.js';
	import FormSelect from '#lib/components/form-select.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SwitchField from '#lib/components/switch-field.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { CHOICES, PREFERENCE_KINDS, type PreferenceName } from '#lib/preferences.js';
	import { keepValues } from '#lib/remote-form.js';
	import { qbittorrentSettings, setAltSpeed, setPreferences } from '#lib/settings.remote.js';
	import { toastForm } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const qbittorrent = $derived(await qbittorrentSettings());

	const TAB_NAMES = {
		downloads: m.settings_tab_downloads,
		connection: m.settings_tab_connection,
		speed: m.settings_tab_speed,
		bittorrent: m.settings_tab_bittorrent
	};

	/** Each tab of preferences is a form of its own. */
	const forms = {
		downloads: setPreferences.for('downloads'),
		connection: setPreferences.for('connection'),
		speed: setPreferences.for('speed'),
		bittorrent: setPreferences.for('bittorrent')
	};
	type PreferencesForm = (typeof forms)['downloads'];

	for (const form of Object.values(forms)) toastForm(() => form, () => m.settings_saved());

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
		const value = qbittorrent.preferences?.[name];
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
	let altSpeed = $derived(qbittorrent.altSpeedEnabled);
</script>

<PageTitle parts={[TAB_NAMES[params.tab](), m.nav_settings()]} />

<!-- A field shows only for a preference qBittorrent reported, and is posted only then. -->
{#snippet toggle(f: PreferencesForm, name: PreferenceName, label: string, description?: string)}
	{@const value = qbittorrent.preferences?.[name]}
	{#if typeof value === 'boolean'}
		<SwitchField id="switch-{name}" field={f.fields[name]} {label} {description} checked={value} />
	{/if}
{/snippet}

<!-- `flag`: a share limit, reported only while on, shows whenever its flag is reported. -->
{#snippet number(f: PreferencesForm, name: PreferenceName, label: string, hint?: string, flag?: PreferenceName)}
	{#if qbittorrent.preferences?.[name] !== undefined || (flag !== undefined && qbittorrent.preferences?.[flag] !== undefined)}
		{@const kind = PREFERENCE_KINDS[name]}
		<div class="narrow-field">
			<TextInput
				id="pref-{name}"
				labelText={label}
				helperText={hint ?? ''}
				{...f.fields[name].as('text', shown(name))}
				type="number"
				inputmode={kind === 'ratio' ? 'decimal' : 'numeric'}
				min={BOUNDS[kind]?.min}
				max={BOUNDS[kind]?.max}
				step={BOUNDS[kind]?.step ?? 1}
				placeholder={kind === 'count' || kind === 'speed' ? m.unlimited() : undefined}
			/>
		</div>
	{/if}
{/snippet}

{#snippet text(f: PreferencesForm, name: PreferenceName, label: string, hint?: string)}
	{@const value = qbittorrent.preferences?.[name]}
	{#if typeof value === 'string'}
		<div class="mono">
			{#if PREFERENCE_KINDS[name] === 'lines'}
				<TextArea
					id="pref-{name}"
					labelText={label}
					helperText={hint ?? ''}
					{...f.fields[name].as('text', value)}
					rows={5}
					spellcheck={false}
				/>
			{:else}
				<TextInput
					id="pref-{name}"
					labelText={label}
					helperText={hint ?? ''}
					{...f.fields[name].as('text', value)}
					required={name === 'save_path'}
					maxlength={4096}
					spellcheck={false}
					autocomplete="off"
				/>
			{/if}
		</div>
	{/if}
{/snippet}

{#snippet choice(
	f: PreferencesForm,
	name: 'content_layout' | 'peer_protocol' | 'encryption' | 'share_limit_action',
	label: string
)}
	{@const value = qbittorrent.preferences?.[name]}
	{#if value !== undefined}
		<div class="choice-field">
			<FormSelect
				id="pref-{name}"
				name={f.fields[name].as('text').name}
				labelText={label}
				items={CHOICES[name].map((choice) => ({ value: choice as string, label: CHOICE_LABELS[choice]() }))}
				{value}
			/>
		</div>
	{/if}
{/snippet}

<!-- A titled group of fields in a tab. -->
{#snippet group(legend: string, body: Snippet)}
	<FormGroup legendText={legend} noMargin>
		<Stack gap={6}>{@render body()}</Stack>
	</FormGroup>
{/snippet}

<!-- One tab of qBittorrent's preferences, the form `f`: saving it changes only the fields it shows. -->
{#snippet preferences(title: string, description: string, body: Snippet<[PreferencesForm]>, f: PreferencesForm)}
	{#if qbittorrent.preferences === null}
		<InlineNotification
			kind="warning"
			lowContrast
			hideCloseButton
			title={m.settings_unavailable()}
			subtitle={qbittorrent.unavailable ?? ''}
		/>
	{:else}
		<form {...f.enhance(keepValues)}>
			<Tile>
				<Stack gap={7}>
					<div>
						<h2>{title}</h2>
						<p class="description">{description}</p>
					</div>
					<Stack gap={7}>{@render body(f)}</Stack>
					<div>
						<Button type="submit">{m.save()}</Button>
					</div>
				</Stack>
			</Tile>
		</form>
	{/if}
{/snippet}

{#snippet downloadsTab(f: PreferencesForm)}
	{@render text(f, 'save_path', m.pref_save_path())}
	{@render toggle(f, 'temp_path_enabled', m.pref_temp_path_enabled())}
	{@render text(f, 'temp_path', m.pref_temp_path(), m.pref_temp_path_hint())}
	<hr />
	{@render toggle(f, 'add_stopped', m.pref_add_stopped())}
	{@render toggle(f, 'add_to_top_of_queue', m.pref_add_to_top_of_queue())}
	{@render toggle(f, 'auto_tmm_enabled', m.pref_auto_tmm_enabled(), m.pref_auto_tmm_enabled_hint())}
	{@render choice(f, 'content_layout', m.pref_content_layout())}
	<hr />
	{@render toggle(f, 'preallocate_all', m.pref_preallocate_all())}
	{@render toggle(f, 'incomplete_files_ext', m.pref_incomplete_files_ext())}
{/snippet}

{#snippet connectionTab(f: PreferencesForm)}
	{#snippet listening()}
		{@render number(f, 'listen_port', m.pref_listen_port())}
		{@render toggle(f, 'upnp', m.pref_upnp())}
		{@render choice(f, 'peer_protocol', m.pref_peer_protocol())}
	{/snippet}
	{#snippet limits()}
		{@render number(f, 'max_connections', m.pref_max_connections(), m.pref_unlimited_hint())}
		{@render number(f, 'max_connections_per_torrent', m.pref_max_connections_per_torrent())}
		{@render number(f, 'max_uploads', m.pref_max_uploads())}
		{@render number(f, 'max_uploads_per_torrent', m.pref_max_uploads_per_torrent())}
	{/snippet}
	{@render group(m.settings_section_listening(), listening)}
	<hr />
	{@render group(m.settings_section_connection_limits(), limits)}
{/snippet}

{#snippet speedTab(f: PreferencesForm)}
	{#snippet global()}
		{@render number(f, 'download_limit', m.limits_download(), m.limits_hint())}
		{@render number(f, 'upload_limit', m.limits_upload())}
	{/snippet}
	{#snippet alternative()}
		{@render number(f, 'alt_download_limit', m.limits_download(), m.limits_hint())}
		{@render number(f, 'alt_upload_limit', m.limits_upload())}
	{/snippet}
	{#snippet scope()}
		{@render toggle(f, 'limit_utp_rate', m.pref_limit_utp_rate())}
		{@render toggle(f, 'limit_tcp_overhead', m.pref_limit_tcp_overhead())}
		{@render toggle(f, 'limit_lan_peers', m.pref_limit_lan_peers())}
	{/snippet}
	{@render group(m.settings_section_global_limits(), global)}
	<hr />
	{@render group(m.settings_section_alt_limits(), alternative)}
	<hr />
	{@render group(m.settings_section_limit_scope(), scope)}
{/snippet}

{#snippet bittorrentTab(f: PreferencesForm)}
	{#snippet privacy()}
		{@render toggle(f, 'dht', m.pref_dht())}
		{@render toggle(f, 'pex', m.pref_pex())}
		{@render toggle(f, 'lsd', m.pref_lsd())}
		{@render choice(f, 'encryption', m.pref_encryption())}
		{@render toggle(f, 'anonymous_mode', m.pref_anonymous_mode())}
	{/snippet}
	{#snippet queue()}
		{@render toggle(f, 'queueing_enabled', m.pref_queueing_enabled())}
		{@render number(f, 'max_active_downloads', m.pref_max_active_downloads(), m.pref_unlimited_hint())}
		{@render number(f, 'max_active_uploads', m.pref_max_active_uploads())}
		{@render number(f, 'max_active_torrents', m.pref_max_active_torrents())}
		{@render toggle(f, 'dont_count_slow_torrents', m.pref_dont_count_slow_torrents())}
	{/snippet}
	{#snippet shareLimits()}
		{@render toggle(f, 'max_ratio_enabled', m.pref_max_ratio_enabled())}
		{@render number(f, 'max_ratio', m.pref_max_ratio(), undefined, 'max_ratio_enabled')}
		{@render toggle(f, 'max_seeding_time_enabled', m.pref_max_seeding_time_enabled())}
		{@render number(f, 'max_seeding_time_minutes', m.pref_max_seeding_time(), undefined, 'max_seeding_time_enabled')}
		{@render choice(f, 'share_limit_action', m.pref_share_limit_action())}
	{/snippet}
	{#snippet trackers()}
		{@render toggle(f, 'add_trackers_enabled', m.pref_add_trackers_enabled())}
		{@render text(f, 'add_trackers', m.pref_add_trackers(), m.pref_add_trackers_hint())}
	{/snippet}
	{@render group(m.settings_section_privacy(), privacy)}
	<hr />
	{@render group(m.settings_section_queue(), queue)}
	<hr />
	{@render group(m.settings_section_share_limits(), shareLimits)}
	<hr />
	{@render group(m.settings_section_trackers(), trackers)}
{/snippet}

{#key params.tab}
	{#if params.tab === 'downloads'}
		{@render preferences(
			m.settings_tab_downloads(),
			m.settings_downloads_description(),
			downloadsTab,
			forms.downloads
		)}
	{:else if params.tab === 'connection'}
		{@render preferences(
			m.settings_tab_connection(),
			m.settings_connection_description(),
			connectionTab,
			forms.connection
		)}
	{:else if params.tab === 'speed'}
		<Stack gap={6}>
			{#if qbittorrent.preferences !== null}
				<Tile>
					<div class="alt-speed">
						<Meter size={20} />
						<Toggle
							id="alt-speed"
							labelText={m.pref_alt_speed_now()}
							helperText={m.pref_alt_speed_now_hint()}
							labelA=""
							labelB=""
							bind:toggled={
								() => altSpeed,
								(enabled) => {
									altSpeed = enabled;
									void runCommand(setAltSpeed(enabled));
								}
							}
						/>
					</div>
				</Tile>
			{/if}
			{@render preferences(m.settings_tab_speed(), m.settings_speed_description(), speedTab, forms.speed)}
		</Stack>
	{:else}
		{@render preferences(
			m.settings_tab_bittorrent(),
			m.settings_bittorrent_description(),
			bittorrentTab,
			forms.bittorrent
		)}
	{/if}
{/key}

<style>
	h2 {
		font-size: var(--cds-heading-03-font-size);
		font-weight: var(--cds-heading-03-font-weight);
		line-height: var(--cds-heading-03-line-height);
	}

	.description {
		margin-block-start: var(--cds-spacing-02);
		color: var(--cds-text-secondary);
	}

	hr {
		margin: 0;
		border: none;
		border-block-start: 1px solid var(--cds-border-subtle);
	}

	.narrow-field {
		max-width: 12rem;
	}

	.choice-field {
		max-width: 18rem;
	}

	.mono :global(input),
	.mono :global(textarea) {
		font-family: var(--cds-code-01-font-family);
	}

	.alt-speed {
		display: flex;
		align-items: flex-start;
		gap: var(--cds-spacing-05);
	}
</style>
