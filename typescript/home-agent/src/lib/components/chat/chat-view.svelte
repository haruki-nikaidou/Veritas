<script lang="ts">
	import { untrack } from 'svelte';
	import { resolve } from '$app/paths';
	import { HugeiconsIcon } from '@hugeicons/svelte';
	import { Attachment01Icon, Cancel01Icon, Delete02Icon, File02Icon } from '@hugeicons/core-free-icons';
	import { toast } from 'svelte-sonner';
	import ApprovalCard from '#lib/components/chat/approval-card.svelte';
	import AssistantMessage from '#lib/components/chat/assistant-message.svelte';
	import ContextIndicator from '#lib/components/chat/context-indicator.svelte';
	import PromptInput from '#lib/components/chat/prompt-input.svelte';
	import SessionFiles from '#lib/components/chat/session-files.svelte';
	import SessionOptions from '#lib/components/chat/session-options.svelte';
	import SessionTitle from '#lib/components/chat/session-title.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageHeader from '#lib/components/page-header.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import * as Alert from 'ui-shadcn/alert';
	import * as Attachment from 'ui-shadcn/attachment';
	import * as Bubble from 'ui-shadcn/bubble';
	import { Button } from 'ui-shadcn/button';
	import * as InputGroup from 'ui-shadcn/input-group';
	import * as Message from 'ui-shadcn/message';
	import * as MessageScroller from 'ui-shadcn/message-scroller';
	import { Separator } from 'ui-shadcn/separator';
	import { cancelTurn, decideApproval, sendMessage } from '#lib/chat.remote.js';
	import { Chat } from '#lib/chat.svelte.js';
	import { errorMessage } from '#lib/errors.js';
	import { downloadHref, fileName, MAX_FILE_BYTES } from '#lib/files.js';
	import { m } from '#lib/paraglide/messages.js';
	import { poll } from '#lib/poll.js';
	import { deleteSession, session, sessionActivity, sessions } from '#lib/sessions.remote.js';
	import { failureMessage, formatBytes, type ApprovalView } from '#lib/views.js';

	/** Session `id`: its transcript, the turn in progress, and the field to write the next message in. */
	let { id }: { id: string } = $props();

	const detail = $derived(await session(id));

	// The page keys this component by session: `id` never changes for one chat.
	const chat = new Chat(
		untrack(() => id),
		() => detail,
		async () => {
			await Promise.all([session(id).refresh(), sessions().refresh()]);
		}
	);

	// A turn that is in progress when the page loads is followed from its start.
	$effect(() => chat.resume());
	$effect(() => () => chat.close());

	/** A file the member attaches to the next message: uploading, or stored at `path`. */
	type Attached = { key: number; name: string; size: number; path: string | null };

	let text = $state('');
	let attached = $state<Attached[]>([]);
	let sending = $state(false);
	let deciding = $state<string | null>(null);
	let deleteOpen = $state(false);
	// On a narrow screen the title field takes the whole header.
	let renaming = $state(false);
	let fileInput = $state<HTMLInputElement | null>(null);
	let nextKey = 0;

	const uploading = $derived(attached.some((file) => file.path === null));
	const streaming = $derived(chat.status === 'streaming');

	// Turns Veritas starts when work ends run with nobody here: follow them.
	const activity = sessionActivity(untrack(() => id));
	$effect(() => poll(streaming ? null : activity, 5000));
	$effect(() => {
		const now = activity.current;
		if (now === undefined || streaming) return;
		const lastSeq = untrack(() => detail.messages.at(-1)?.seq ?? 0);
		const known = untrack(() => detail);
		if (
			now.liveTurnId !== known.liveTurnId ||
			now.lastSeq !== lastSeq ||
			now.waitingNotices !== known.waitingNotices.length
		) {
			void session(id).refresh();
		}
	});

	async function upload(file: File) {
		if (file.size > MAX_FILE_BYTES) {
			toast.error(m.file_too_large());
			return;
		}
		const key = nextKey++;
		attached.push({ key, name: file.name, size: file.size, path: null });
		const body = new FormData();
		body.set('file', file);
		try {
			const response = await fetch(resolve('/s/[id]/files', { id }), { method: 'POST', body });
			if (!response.ok) {
				const failure: unknown = await response.json().catch(() => null);
				const message =
					typeof failure === 'object' && failure !== null && 'message' in failure && typeof failure.message === 'string'
						? failure.message
						: m.error_failed();
				throw new Error(message);
			}
			const { path } = (await response.json()) as { path: string; size: number };
			// A file stored under a name already attached replaces it.
			attached = attached.filter((item) => item.path !== path);
			const item = attached.find((candidate) => candidate.key === key);
			if (item) item.path = path;
		} catch (e) {
			attached = attached.filter((item) => item.key !== key);
			toast.error(e instanceof Error ? e.message : m.error_failed());
		}
	}

	async function send() {
		const message = { text: text.trim(), attachments: attached.flatMap((file) => (file.path === null ? [] : [file.path])) };
		sending = true;
		try {
			const { turnId } = await sendMessage({ sessionId: id, ...message });
			text = '';
			attached = [];
			chat.follow(turnId, message);
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			sending = false;
		}
	}

	async function stop() {
		try {
			await cancelTurn({ sessionId: id });
		} catch (e) {
			toast.error(errorMessage(e));
		}
	}

	async function decide(approval: ApprovalView, approve: boolean) {
		deciding = approval.id;
		try {
			const { turnId } = await decideApproval({ sessionId: id, approvalId: approval.id, approve });
			chat.decided(approval.id);
			chat.follow(turnId);
		} catch (e) {
			toast.error(errorMessage(e));
		} finally {
			deciding = null;
		}
	}
</script>

<PageTitle parts={[detail.session.title || m.nav_new_conversation()]} />

{#snippet attachments(paths: string[])}
	<Attachment.Group class="justify-end">
		{#each paths as path (path)}
			<Attachment.Root size="sm">
				<Attachment.Media><HugeiconsIcon icon={File02Icon} strokeWidth={2} /></Attachment.Media>
				<Attachment.Content>
					<Attachment.Title>{fileName(path)}</Attachment.Title>
				</Attachment.Content>
				<Attachment.Trigger>
					{#snippet child({ props })}
						<a {...props} href={downloadHref(path, id)} download={fileName(path)} aria-label={m.files_download({ name: fileName(path) })}></a>
					{/snippet}
				</Attachment.Trigger>
			</Attachment.Root>
		{/each}
	</Attachment.Group>
{/snippet}

{#snippet userMessage(messageText: string, paths: string[])}
	<Message.Root align="end">
		<Message.Content>
			{#if paths.length > 0}
				{@render attachments(paths)}
			{/if}
			<Bubble.Root align="end" variant="muted">
				<Bubble.Content class="whitespace-pre-wrap">{messageText}</Bubble.Content>
			</Bubble.Root>
		</Message.Content>
	</Message.Root>
{/snippet}

<PageHeader>
	<SessionTitle session={detail.session} bind:editing={renaming} />
	<div class={['ms-auto flex shrink-0 items-center gap-1', renaming && 'max-sm:hidden']}>
		<ContextIndicator tokens={detail.session.contextTokens} />
		<SessionOptions session={detail.session} />
		<SessionFiles sessionId={id} />
		<Button
			variant="ghost"
			size="icon-sm"
			title={m.session_delete()}
			aria-label={m.session_delete()}
			onclick={() => (deleteOpen = true)}
		>
			<HugeiconsIcon icon={Delete02Icon} strokeWidth={2} />
		</Button>
		<ConfirmForm
			form={deleteSession}
			bind:open={deleteOpen}
			title={m.session_delete_title()}
			description={m.session_delete_description()}
			confirm={m.delete()}
		>
			<input {...deleteSession.fields.session.as('hidden', id)} />
		</ConfirmForm>
	</div>
</PageHeader>

<MessageScroller.Provider autoScroll defaultScrollPosition="end">
	<MessageScroller.Root class="min-h-0 flex-1">
		<MessageScroller.Viewport>
			<MessageScroller.Content class="mx-auto w-full max-w-3xl px-4 py-6 max-sm:px-3">
				{#each chat.messages as message (message.id)}
					<MessageScroller.Item messageId={message.id} scrollAnchor={message.kind === 'user' && !message.internal}>
						{#if message.kind === 'user'}
							{#if message.internal}
								<p class="text-center text-xs text-muted">{message.text}</p>
							{:else}
								{#each message.notices as notice, index (index)}
									<p class="mb-3 text-center text-xs text-muted">{notice}</p>
								{/each}
								{@render userMessage(message.text, message.attachments)}
							{/if}
						{:else if message.kind === 'assistant'}
							<AssistantMessage parts={message.parts} stopped={message.stopped} />
						{:else}
							<Alert.Root variant={message.ending.kind === 'failed' ? 'destructive' : 'default'}>
								<Alert.Title>
									{#if message.ending.kind === 'failed'}
										{m.notice_failed()}
									{:else if message.ending.kind === 'interrupted'}
										{m.notice_interrupted()}
									{:else}
										{m.notice_cancelled()}
									{/if}
								</Alert.Title>
								{#if message.ending.kind !== 'cancelled' || message.attempted.length > 0}
									<Alert.Description>
										{#if message.ending.kind === 'failed'}
											<p>{failureMessage(message.ending.reason)}</p>
										{:else if message.ending.kind === 'interrupted'}
											<p>{m.notice_interrupted_description()}</p>
										{/if}
										{#if message.attempted.length > 0}
											<p>{m.notice_attempted({ operations: message.attempted.join(', ') })}</p>
										{/if}
									</Alert.Description>
								{/if}
							</Alert.Root>
						{/if}
					</MessageScroller.Item>
					{#if message.seq === detail.session.summaryThroughSeq}
						<MessageScroller.Item>
							<div class="flex items-center gap-3 text-xs text-muted">
								<Separator class="flex-1" />
								<span>{m.chat_summarized()}</span>
								<Separator class="flex-1" />
							</div>
						</MessageScroller.Item>
					{/if}
				{/each}
				{#if chat.outgoing !== null}
					<MessageScroller.Item scrollAnchor>
						{@render userMessage(chat.outgoing.text, chat.outgoing.attachments)}
					</MessageScroller.Item>
				{/if}
				{#if chat.live !== null}
					<MessageScroller.Item>
						{#if chat.live.length > 0}
							<AssistantMessage parts={chat.live} streaming />
						{:else}
							<p class="shimmer text-sm text-muted">{m.chat_waiting()}</p>
						{/if}
					</MessageScroller.Item>
				{/if}
				{#each chat.pending as approval (approval.id)}
					<MessageScroller.Item>
						<ApprovalCard
							{approval}
							busy={deciding !== null || streaming}
							ondecide={(approve) => decide(approval, approve)}
						/>
					</MessageScroller.Item>
				{/each}
				{#each detail.waitingNotices as notice (notice.id)}
					<MessageScroller.Item>
						<Alert.Root>
							<Alert.Title>{m.notice_waiting()}</Alert.Title>
							<Alert.Description><p class="break-words">{notice.text}</p></Alert.Description>
						</Alert.Root>
					</MessageScroller.Item>
				{/each}
			</MessageScroller.Content>
		</MessageScroller.Viewport>
		<MessageScroller.Button />
	</MessageScroller.Root>
</MessageScroller.Provider>

{#snippet attachedFiles()}
	{#each attached as file (file.key)}
		<Attachment.Root size="sm" state={file.path === null ? 'uploading' : 'done'}>
			<Attachment.Media><HugeiconsIcon icon={File02Icon} strokeWidth={2} /></Attachment.Media>
			<Attachment.Content>
				<Attachment.Title>{file.name}</Attachment.Title>
				<Attachment.Description>{formatBytes(file.size)}</Attachment.Description>
			</Attachment.Content>
			<Attachment.Actions>
				<Attachment.Action
					aria-label={m.chat_remove_attachment({ name: file.name })}
					onclick={() => (attached = attached.filter((item) => item.key !== file.key))}
				>
					<HugeiconsIcon icon={Cancel01Icon} strokeWidth={2} />
				</Attachment.Action>
			</Attachment.Actions>
		</Attachment.Root>
	{/each}
{/snippet}

<div class="mx-auto w-full max-w-3xl shrink-0 px-4 pb-4 max-sm:px-3 max-sm:pb-3">
	<input
		bind:this={fileInput}
		type="file"
		multiple
		class="sr-only"
		tabindex={-1}
		onchange={(event) => {
			for (const file of event.currentTarget.files ?? []) void upload(file);
			event.currentTarget.value = '';
		}}
	/>
	<PromptInput
		bind:value={text}
		{streaming}
		disabled={sending || uploading}
		placeholder={m.chat_placeholder()}
		onsend={send}
		onstop={stop}
		top={attached.length > 0 ? attachedFiles : undefined}
	>
		{#snippet tools()}
			<InputGroup.Button
				size="icon-sm"
				variant="outline"
				class="rounded-full"
				aria-label={m.chat_attach()}
				title={m.chat_attach()}
				onclick={() => fileInput?.click()}
			>
				<HugeiconsIcon icon={Attachment01Icon} strokeWidth={2} />
			</InputGroup.Button>
		{/snippet}
	</PromptInput>
</div>
