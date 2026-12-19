<script lang="ts">
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { m } from '#lib/paraglide/messages.js';
	import { revokeOtherSessions, revokeSession, sessions } from '#lib/sessions.remote.js';

	const list = $derived(await sessions());
</script>

<div class="flex flex-col gap-6">
	<div class="flex flex-wrap items-center gap-3">
		<h1 class="text-2xl font-semibold">{m.sessions_title()}</h1>
		{#if list.some((session) => !session.current)}
			<div class="ms-auto">
				<ConfirmForm
					form={revokeOtherSessions}
					label={m.sessions_revoke_others()}
					title={m.sessions_revoke_others_title()}
					description={m.sessions_revoke_others_description()}
					variant="outline"
					success={(result) => m.sessions_revoked_others({ count: result.revoked })}
				/>
			</div>
		{/if}
	</div>

	<Table.Root>
		<Table.Header>
			<Table.Row>
				<Table.Head>{m.sessions_device()}</Table.Head>
				<Table.Head>{m.sessions_ip()}</Table.Head>
				<Table.Head>{m.sessions_last_seen()}</Table.Head>
				<Table.Head>{m.created_at()}</Table.Head>
				<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
			</Table.Row>
		</Table.Header>
		<Table.Body>
			{#each list as session (session.id)}
				{@const revoke = revokeSession.for(session.id)}
				<Table.Row>
					<Table.Cell>
						<span class="font-medium">{session.device}</span>
						{#if session.current}
							<Badge variant="secondary">{m.sessions_this_device()}</Badge>
						{/if}
					</Table.Cell>
					<Table.Cell class="text-muted-foreground">{session.ip ?? ''}</Table.Cell>
					<Table.Cell class="text-muted-foreground">
						{session.lastSeenAt ? formatDate(session.lastSeenAt) : ''}
					</Table.Cell>
					<Table.Cell class="text-muted-foreground">
						{session.createdAt ? formatDate(session.createdAt) : ''}
					</Table.Cell>
					<Table.Cell>
						{#if session.current}
							<ConfirmForm
								form={revoke}
								label={m.sessions_sign_out()}
								title={m.sessions_sign_out_title()}
								description={m.sessions_sign_out_description()}
							>
								<input {...revoke.fields.current.as('hidden', 'true')} />
							</ConfirmForm>
						{:else}
							<ConfirmForm
								form={revoke}
								label={m.sessions_revoke()}
								title={m.sessions_revoke_title()}
								description={m.sessions_revoke_description({ device: session.device })}
								success={() => m.sessions_revoked()}
							>
								<input {...revoke.fields.current.as('hidden', 'false')} />
							</ConfirmForm>
						{/if}
					</Table.Cell>
				</Table.Row>
			{/each}
		</Table.Body>
	</Table.Root>
</div>
