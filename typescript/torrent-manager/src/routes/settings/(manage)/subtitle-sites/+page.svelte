<script lang="ts">
	import { EmptyState } from 'carbon-components-svelte';
	import ClosedCaption from 'carbon-icons-svelte/lib/ClosedCaption.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SettingsTile from '#lib/components/settings-tile.svelte';
	import { m } from '#lib/paraglide/messages.js';
</script>

<PageTitle parts={[m.settings_subtitle_sites(), m.nav_settings()]} />

<!-- Veritas knows no site with subtitles alone yet: those of a tracker come with its account. -->
<SettingsTile title={m.settings_subtitle_sites()} description={m.settings_subtitle_sites_description()}>
	<EmptyState size="sm" titleText={m.subtitle_sites_none()}>
		<svelte:fragment slot="illustration"><ClosedCaption size={32} /></svelte:fragment>
	</EmptyState>
</SettingsTile>
