<script lang="ts">
	import { untrack } from 'svelte';
	import {
		Button,
		ComposedModal,
		InlineLoading,
		InlineNotification,
		Link,
		ModalBody,
		ModalFooter,
		ModalHeader,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow
	} from 'carbon-components-svelte';
	import Launch from 'carbon-icons-svelte/lib/Launch.svelte';
	import { toast } from 'ui-carbon/toast';
	import FormAlert from '#lib/components/form-alert.svelte';
	import { formatBytes, formatRatio } from '#lib/format.js';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { downloadSiteTorrent, previewSiteDownload } from '#lib/sites.remote.js';
	import type { SiteTorrentView } from '#lib/sites.js';
	import { toastForm } from '#lib/toast.svelte.js';

	/**
	 * Asks before `torrent` is downloaded from `site`: it shows what that does
	 * to the site's account first, so it cannot start before the site told.
	 */
	let {
		open = $bindable(false),
		site,
		torrent
	}: { open: boolean; site: { id: string; name: string }; torrent: SiteTorrentView | undefined } = $props();

	const { fields } = downloadSiteTorrent;

	const asked = $derived(
		open && torrent
			? previewSiteDownload({ site: site.id, torrentId: torrent.id, countedBytes: torrent.countedBytes })
			: null
	);
	const answer = $derived(asked?.ready ? asked.current : null);
	const preview = $derived(answer?.value ?? null);
	/** Why the site told nothing. */
	const failure = $derived(asked?.error?.message ?? answer?.unavailable ?? null);
	const pending = $derived(downloadSiteTorrent.pending > 0);

	/** Whether the form was submitted since the modal opened: only then are its issues this opening's. */
	let tried = $state(false);
	/** Counts the openings: each mounts the form anew. */
	let opening = $state(0);

	toastForm(() => downloadSiteTorrent, () => m.toast_added(), { failures: false });

	$effect.pre(() => {
		if (!open) return;
		untrack(() => {
			fields.set({});
			tried = false;
			opening++;
		});
	});

	/** The ratio, `∞` while nothing was downloaded. */
	const ratio = (value: number | null) => formatRatio(value ?? -1);
	const ucoin = (value: number) => Math.round(value).toLocaleString(getLocale());
</script>

{#snippet amount(label: string, value: string)}
	<StructuredListRow>
		<StructuredListCell>{label}</StructuredListCell>
		<StructuredListCell><span class="amount">{value}</span></StructuredListCell>
	</StructuredListRow>
{/snippet}

<ComposedModal bind:open lazy>
	{#key opening}
		<form
			{...downloadSiteTorrent.enhance(async ({ submit }) => {
				const submitted = opening;
				tried = true;
				// `updates()`: refreshing the page's queries would ask the site for all of them again.
				const done = await submit().updates();
				if (submitted === opening && open) {
					if (done) open = false;
				} else if (!done) {
					// The modal that would say so was closed meanwhile.
					for (const issue of fields.allIssues() ?? []) toast.error(issue.message);
				}
			})}
		>
			<ModalHeader title={m.pt_download_title({ site: site.name })} iconDescription={m.dialog_close()} />
			<ModalBody hasForm>
				<Stack gap={6}>
					<p class="name">{torrent?.title}</p>
					<FormAlert issues={tried ? fields.allIssues() : undefined} />
					{#if failure !== null}
						<InlineNotification
							kind="error"
							lowContrast
							hideCloseButton
							title={m.site_unavailable_title({ site: site.name })}
							subtitle={failure}
						/>
					{:else if preview === null || torrent === undefined}
						<InlineLoading description={m.pt_preview_loading({ site: site.name })} />
					{:else}
						<StructuredList condensed flush>
							<StructuredListBody>
								{@render amount(m.pt_uploaded(), formatBytes(preview.uploadedBytes))}
								{@render amount(m.pt_downloaded(), formatBytes(preview.downloadedBytes))}
								{@render amount(m.pt_ratio(), ratio(preview.ratio))}
								{@render amount(m.pt_counted(), formatBytes(torrent.countedBytes))}
								{@render amount(m.pt_ratio_after(), ratio(preview.ratioAfter))}
							</StructuredListBody>
						</StructuredList>
						{#if preview.fallsBelow !== null}
							<InlineNotification
								kind="warning"
								lowContrast
								hideCloseButton
								title={m.pt_ratio_warning_title({ mark: preview.fallsBelow.toFixed(1) })}
								subtitle={m.pt_ratio_warning({
									before: ratio(preview.ratio),
									after: ratio(preview.ratioAfter)
								})}
							/>
						{/if}
						{#if preview.u2 !== null}
							{@const { freeDayCost, magicUrl } = preview.u2}
							{@const owned = ucoin(Number(preview.u2.ucoin))}
							<InlineNotification kind="info" lowContrast hideCloseButton title={m.pt_magic_title()}>
								<svelte:fragment slot="subtitleChildren">
									<p>
										{freeDayCost === null
											? m.pt_magic_no_estimate({ ucoin: owned })
											: m.pt_magic_estimate({ cost: ucoin(freeDayCost), ucoin: owned })}
									</p>
									<Link href={magicUrl} target="_blank" rel="noreferrer" icon={Launch}>{m.pt_magic_link()}</Link>
								</svelte:fragment>
							</InlineNotification>
						{/if}
					{/if}
				</Stack>
				<input {...fields.site.as('hidden', site.id)} />
				<input {...fields.torrent_id.as('hidden', torrent?.id ?? '')} />
			</ModalBody>
			<ModalFooter>
				<Button kind="secondary" onclick={() => (open = false)}>{m.dialog_cancel()}</Button>
				<Button type="submit" disabled={preview === null || pending}>
					{pending ? m.pt_download_waiting({ site: site.name }) : m.pt_download()}
				</Button>
			</ModalFooter>
		</form>
	{/key}
</ComposedModal>

<style>
	/* The modal lays out its header, body and footer as its own grid rows. */
	form {
		display: contents;
	}

	.name {
		overflow-wrap: anywhere;
	}

	.amount {
		font-variant-numeric: tabular-nums;
	}
</style>
