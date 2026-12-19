<script lang="ts">
	import { enhance } from '$app/forms';
	import { IconDatabase } from '@tabler/icons-svelte';
	import { bytesToGibInput, formatBytes, percentUsed } from '#lib/bytes.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import { Badge } from '#lib/components/ui/badge/index.js';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import { formAction } from '#lib/form-action.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		(result) => {
			switch (result.done) {
				case 'default_limit':
					return m.storage_limits_default_saved();
				case 'limit_set':
					return m.storage_limits_limit_set();
				case 'limit_cleared':
					return m.storage_limits_cleared();
			}
		}
	);
</script>

{#snippet limitField(id: string, value: string)}
	<Field.Field>
		<Field.FieldLabel for={id}>{m.storage_limits_limit()}</Field.FieldLabel>
		<Input {id} name="limit" inputmode="decimal" pattern={'\\d+(\\.\\d{1,3})?'} {value} required />
		<Field.FieldDescription>{m.storage_limits_limit_hint()}</Field.FieldDescription>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-8">
	<div class="flex flex-col gap-1">
		<h2 class="text-xl font-semibold">{m.storage_nav_limits()}</h2>
		<p class="text-muted-foreground">{m.storage_limits_page_description()}</p>
	</div>

	<section class="flex flex-col gap-4">
		<h3 class="text-lg font-semibold">{m.storage_limits_default()}</h3>
		<form
			method="POST"
			action={formAction('default_limit')}
			class="flex flex-wrap items-end gap-3"
			use:enhance={() =>
				({ update }) =>
					update({ reset: false })}
		>
			<Field.Field class="w-48">
				<Field.FieldLabel for="default-limit">{m.storage_limits_limit()}</Field.FieldLabel>
				<Input
					id="default-limit"
					name="limit"
					inputmode="decimal"
					pattern={'\\d+(\\.\\d{1,3})?'}
					value={bytesToGibInput(BigInt(data.defaultLimitBytes))}
					required
				/>
			</Field.Field>
			<Button type="submit">{m.save()}</Button>
		</form>
		<p class="text-sm text-muted-foreground">{m.storage_limits_default_hint()}</p>
	</section>

	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<h3 class="text-lg font-semibold">{m.storage_limits_members()}</h3>
			<div class="ms-auto">
				<FormDialog
					action="?/set_limit_for"
					label={m.storage_limits_set_for()}
					title={m.storage_limits_set_for()}
					submit={m.save()}
					variant="default"
					size="default"
				>
					<UsernameField id="set-limit-for-username" />
					{@render limitField('set-limit-for-limit', '')}
				</FormDialog>
			</div>
		</div>

		<Deferred value={data.members}>
			{#snippet children(members)}
				{#if members.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconDatabase /></Empty.Media>
							<Empty.Title>{m.storage_limits_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.storage_limits_member()}</Table.Head>
								<Table.Head>{m.storage_limits_limit()}</Table.Head>
								<Table.Head>{m.storage_limits_used()}</Table.Head>
								<Table.Head class="w-40"><span class="sr-only">{m.storage_limits_used()}</span></Table.Head>
								<Table.Head><span class="sr-only">{m.actions()}</span></Table.Head>
							</Table.Row>
						</Table.Header>
						<Table.Body>
							{#each members as member (member.memberId)}
								<Table.Row>
									<Table.Cell>
										<div class="flex flex-col">
											<span class="font-medium">{member.name}</span>
											{#if member.username !== null && member.username !== member.name}
												<span class="text-xs text-muted-foreground">@{member.username}</span>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell>
										<div class="flex items-center gap-2">
											<span class="tabular-nums">{formatBytes(BigInt(member.limitBytes))}</span>
											{#if member.limitOverridden}
												<Badge variant="outline">{m.storage_limits_own()}</Badge>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell class="tabular-nums">{formatBytes(BigInt(member.usedBytes))}</Table.Cell>
									<Table.Cell>
										<Progress value={percentUsed(member.usedBytes, member.limitBytes)} max={100} />
									</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<FormDialog
												action="?/set_limit"
												label={m.storage_limits_set()}
												title={m.storage_limits_set_title({ member: member.name })}
												submit={m.save()}
												fields={{ member_id: member.memberId }}
											>
												{@render limitField(`set-limit-${member.memberId}`, bytesToGibInput(BigInt(member.limitBytes)))}
											</FormDialog>
											{#if member.limitOverridden}
												<ConfirmForm
													action="?/clear_limit"
													label={m.storage_limits_clear()}
													title={m.storage_limits_clear_title({ member: member.name })}
													description={m.storage_limits_clear_description()}
													fields={{ member_id: member.memberId }}
												/>
											{/if}
										</div>
									</Table.Cell>
								</Table.Row>
							{/each}
						</Table.Body>
					</Table.Root>
				{/if}
			{/snippet}
		</Deferred>
	</section>
</div>
