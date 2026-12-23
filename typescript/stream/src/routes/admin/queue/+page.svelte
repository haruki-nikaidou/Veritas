<script lang="ts">
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { InboxIcon, Unlink04Icon } from '@hugeicons/core-free-icons';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import * as Alert from 'ui-shadcn/alert';
	import { Badge, type BadgeVariant } from 'ui-shadcn/badge';
	import * as Empty from 'ui-shadcn/empty';
	import * as Table from 'ui-shadcn/table';
	import { m } from '#lib/paraglide/messages.js';
	import { getLocale } from '#lib/paraglide/runtime.js';
	import { poll } from '#lib/poll.js';
	import { dismissSubmission, submissions as submissionsQuery } from '#lib/queue.remote.js';
	import {
		failureSentence,
		formatBytes,
		refusalSentence,
		type SubmissionStateView,
		type SubmissionView
	} from '#lib/stream.js';

	const query = submissionsQuery();
	const { submissions, agentOnline } = $derived(await query);

	$effect(() => poll(query, 2000));

	const STATES: Record<SubmissionStateView, { label: () => string; variant: BadgeVariant }> = {
		receiving: { label: m.state_receiving, variant: 'secondary' },
		queued: { label: m.state_queued, variant: 'secondary' },
		packaging: { label: m.state_packaging, variant: 'secondary' },
		ready: { label: m.state_ready, variant: 'default' },
		refused: { label: m.state_refused, variant: 'destructive' },
		failed: { label: m.state_failed, variant: 'destructive' }
	};

	/** What a submission is doing, or why it ended as it did. */
	function status(submission: SubmissionView): string {
		switch (submission.state) {
			case 'receiving':
				return m.queue_received({
					received: formatBytes(submission.receivedBytes),
					size: formatBytes(submission.sizeBytes)
				});
			case 'refused':
				return refusalSentence(submission.refusal ?? '', submission.refusalDetail);
			case 'failed':
				return failureSentence(submission.failure ?? '');
			default:
				return submission.progress;
		}
	}

	const dateFormat = $derived(new Intl.DateTimeFormat(getLocale(), { dateStyle: 'medium', timeStyle: 'short' }));
</script>

<PageTitle parts={[m.nav_queue(), m.nav_admin()]} />

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-6xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<h1 class="text-2xl font-semibold">{m.nav_queue()}</h1>

		{#if !agentOnline}
			<Alert.Root variant="destructive">
				<HugeiconsIcon icon={Unlink04Icon} strokeWidth={2} />
				<Alert.Title>{m.agent_offline_title()}</Alert.Title>
				<Alert.Description>{m.agent_offline_description()}</Alert.Description>
			</Alert.Root>
		{/if}

		{#if submissions.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><HugeiconsIcon icon={InboxIcon} strokeWidth={2} /></Empty.Media>
					<Empty.Title>{m.queue_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<Table.Root>
				<Table.Header>
					<Table.Row>
						<Table.Head>{m.queue_episode()}</Table.Head>
						<Table.Head>{m.queue_source()}</Table.Head>
						<Table.Head>{m.queue_state()}</Table.Head>
						<Table.Head>{m.queue_status()}</Table.Head>
						<Table.Head>{m.queue_created()}</Table.Head>
						<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
					</Table.Row>
				</Table.Header>
				<Table.Body>
					{#each submissions as submission (submission.id)}
						{@const state = STATES[submission.state]}
						<Table.Row>
							<Table.Cell class="font-medium">
								{m.queue_episode_of({ title: submission.titleName, number: submission.episodeNumber })}
							</Table.Cell>
							<Table.Cell>{submission.source === 'grant' ? m.source_grant() : m.source_upload()}</Table.Cell>
							<Table.Cell><Badge variant={state.variant}>{state.label()}</Badge></Table.Cell>
							<Table.Cell class="max-w-96 whitespace-normal text-muted">{status(submission)}</Table.Cell>
							<Table.Cell class="tabular-nums">{dateFormat.format(new Date(submission.createdAt))}</Table.Cell>
							<Table.Cell class="text-end">
								{#if submission.state === 'refused' || submission.state === 'failed'}
									{@const dismiss = dismissSubmission.for(submission.id)}
									<ConfirmForm
										form={dismiss}
										label={m.queue_dismiss()}
										title={m.queue_dismiss_title()}
										description={m.queue_dismiss_description()}
										confirm={m.queue_dismiss()}
										variant="outline"
									>
										<input {...dismiss.fields.id.as('hidden', submission.id)} />
									</ConfirmForm>
								{/if}
							</Table.Cell>
						</Table.Row>
					{/each}
				</Table.Body>
			</Table.Root>
		{/if}
	</div>
</div>
