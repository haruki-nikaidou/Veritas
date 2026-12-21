<script lang="ts">
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { AlertCircleIcon, Upload01Icon } from '@hugeicons/core-free-icons';
	import * as Alert from 'ui-shadcn/alert';
	import { Button } from 'ui-shadcn/button';
	import * as Field from 'ui-shadcn/field';
	import { Input } from 'ui-shadcn/input';
	import { Progress } from 'ui-shadcn/progress';
	import { m } from '#lib/paraglide/messages.js';
	import { formatBytes, MAX_UPLOAD_BYTES } from '#lib/stream.js';

	/**
	 * Upload a video file as the episode's video. The file goes as the body
	 * of one request to `/upload/<episode>`, which streams it to app-server;
	 * `onuploaded` runs once app-server has all of it.
	 */
	let { episodeId, onuploaded }: { episodeId: string; onuploaded: () => void } = $props();

	let file = $state<File | null>(null);
	/** The bytes sent while an upload is out; `null` otherwise. */
	let sent = $state<number | null>(null);
	let failure = $state<string | null>(null);
	let element: HTMLFormElement;

	function choose(event: Event & { currentTarget: HTMLInputElement }) {
		file = event.currentTarget.files?.[0] ?? null;
		failure = file !== null && file.size > MAX_UPLOAD_BYTES ? m.error_too_large() : null;
	}

	/** The message of an error response (SvelteKit answers `{ message }`), else the status's. */
	function messageOf(request: XMLHttpRequest): string {
		try {
			const body: unknown = JSON.parse(request.responseText);
			if (typeof body === 'object' && body !== null && 'message' in body && typeof body.message === 'string') {
				return body.message;
			}
		} catch {
			// Not JSON: a proxy's page, say.
		}
		return m.upload_failed({ status: request.status });
	}

	function upload(event: SubmitEvent) {
		event.preventDefault();
		if (file === null || file.size > MAX_UPLOAD_BYTES || sent !== null) return;
		const chosen = file;
		const request = new XMLHttpRequest();
		request.open('POST', resolve('/upload/[episode]', { episode: episodeId }));
		request.setRequestHeader('content-type', 'application/octet-stream');
		request.setRequestHeader('accept', 'application/json');
		request.upload.onprogress = (progress) => (sent = progress.loaded);
		request.onload = () => {
			sent = null;
			if (request.status === 200) {
				element.reset();
				file = null;
				onuploaded();
			} else {
				failure = messageOf(request);
			}
		};
		request.onerror = () => {
			sent = null;
			failure = m.error_network();
		};
		failure = null;
		sent = 0;
		request.send(chosen);
	}
</script>

<form bind:this={element} onsubmit={upload} class="flex w-full flex-col gap-4">
	{#if failure !== null}
		<Alert.Root variant="destructive">
			<HugeiconsIcon icon={AlertCircleIcon} strokeWidth={2} />
			<Alert.Description>{failure}</Alert.Description>
		</Alert.Root>
	{/if}
	<Field.Field>
		<Field.FieldLabel for="upload-video">{m.upload_file()}</Field.FieldLabel>
		<Input
			id="upload-video"
			type="file"
			accept=".mkv,.mp4,video/x-matroska,video/mp4"
			onchange={choose}
			disabled={sent !== null}
			required
		/>
		<Field.FieldDescription>{m.upload_file_hint()}</Field.FieldDescription>
	</Field.Field>
	{#if sent !== null && file !== null}
		<div class="flex flex-col gap-1">
			<Progress value={sent} max={file.size} />
			<p class="text-sm text-muted-foreground tabular-nums">
				{m.upload_progress({ sent: formatBytes(sent), size: formatBytes(file.size) })}
			</p>
		</div>
	{/if}
	<Button type="submit" class="self-start" disabled={file === null || file.size > MAX_UPLOAD_BYTES || sent !== null}>
		<HugeiconsIcon icon={Upload01Icon} strokeWidth={2} data-icon="inline-start" />
		{m.upload_submit()}
	</Button>
</form>
