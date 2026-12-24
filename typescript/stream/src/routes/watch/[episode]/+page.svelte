<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { VideoOffIcon } from '@hugeicons/core-free-icons';
	import PageTitle from '#lib/components/page-title.svelte';
	import Player from '#lib/components/player/player.svelte';
	import { Button } from 'ui-shadcn/button';
	import * as Empty from 'ui-shadcn/empty';
	import { playback as playbackQuery } from '#lib/library.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { params }: PageProps = $props();

	const playback = $derived(await playbackQuery(params.episode));
</script>

<PageTitle
	parts={playback === null
		? [m.error_no_video()]
		: [playback.title.name, m.episode_label({ number: playback.episode.number })]}
/>

<div class="fixed inset-0 bg-black text-white">
	{#if playback === null}
		<div class="flex size-full items-center justify-center p-4">
			<Empty.Root>
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={VideoOffIcon} strokeWidth={2} /></Empty.Media>
					<Empty.Title class="text-white">{m.error_no_video()}</Empty.Title>
				</Empty.Header>
				<Empty.Content>
					<Button href={resolve('/(app)/library')} variant="secondary" size="sm">{m.nav_library()}</Button>
				</Empty.Content>
			</Empty.Root>
		</div>
	{:else}
		{#key playback.episode.id}
			<Player
				title={playback.title}
				episode={playback.episode}
				video={playback.video}
				audio={playback.audio}
				subtitles={playback.subtitles}
				chapters={playback.chapters}
				resumeMs={playback.resumeMs}
				next={playback.next}
			/>
		{/key}
	{/if}
</div>
