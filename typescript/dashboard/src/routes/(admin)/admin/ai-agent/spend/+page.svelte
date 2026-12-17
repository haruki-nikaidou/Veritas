<script lang="ts">
	import { enhance } from '$app/forms';
	import { IconCoin } from '@tabler/icons-svelte';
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
	import { formatUsd, microToUsdInput } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(
		() => form,
		(result) => {
			switch (result.done) {
				case 'default_budget':
					return m.ai_spend_default_budget_saved();
				case 'budget_set':
					return m.ai_spend_budget_set();
				case 'budget_cleared':
					return m.ai_spend_budget_cleared();
			}
		}
	);

	/** The share of `budgetMicroUsd` spent, in percent, at most 100; a zero budget is used up. */
	function percentSpent(spentNanoUsd: string, budgetMicroUsd: string): number {
		const budgetNano = Number(budgetMicroUsd) * 1000;
		return budgetNano === 0 ? 100 : Math.min(100, (Number(spentNanoUsd) / budgetNano) * 100);
	}
</script>

{#snippet budgetField(id: string, value: string)}
	<Field.Field>
		<Field.FieldLabel for={id}>{m.ai_spend_budget()}</Field.FieldLabel>
		<Input {id} name="budget" inputmode="decimal" pattern={'\\d+(\\.\\d{1,6})?'} {value} required />
		<Field.FieldDescription>{m.ai_spend_budget_hint()}</Field.FieldDescription>
	</Field.Field>
{/snippet}

<div class="flex flex-col gap-8">
	<div class="flex flex-col gap-1">
		<h1 class="text-2xl font-semibold">{m.ai_nav_spend()}</h1>
		<p class="text-muted-foreground">{m.ai_spend_page_description()}</p>
	</div>

	<section class="flex flex-col gap-4">
		<div class="flex flex-col gap-1">
			<h2 class="text-xl font-semibold">{m.ai_spend_default_budget()}</h2>
			<p class="text-sm text-muted-foreground">{m.ai_spend_description()}</p>
		</div>
		<form
			method="POST"
			action={formAction('default_budget')}
			class="flex flex-wrap items-end gap-3"
			use:enhance={() =>
				({ update }) =>
					update({ reset: false })}
		>
			<Field.Field class="w-48">
				<Field.FieldLabel for="default-budget">{m.ai_spend_budget()}</Field.FieldLabel>
				<Input
					id="default-budget"
					name="budget"
					inputmode="decimal"
					pattern={'\\d+(\\.\\d{1,6})?'}
					value={microToUsdInput(BigInt(data.defaultBudgetMicroUsd))}
					required
				/>
			</Field.Field>
			<Button type="submit">{m.save()}</Button>
		</form>
		<p class="text-sm text-muted-foreground">{m.ai_spend_default_budget_hint()}</p>
	</section>

	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<h2 class="text-xl font-semibold">{m.ai_spend_members()}</h2>
			<div class="ms-auto">
				<FormDialog
					action="?/set_budget_for"
					label={m.ai_spend_set_budget_for()}
					title={m.ai_spend_set_budget_for()}
					submit={m.save()}
					variant="default"
					size="default"
				>
					<UsernameField id="set-budget-for-username" />
					{@render budgetField('set-budget-for-budget', '')}
				</FormDialog>
			</div>
		</div>

		<Deferred value={data.members}>
			{#snippet children(members)}
				{#if members.length === 0}
					<Empty.Root class="border border-dashed">
						<Empty.Header>
							<Empty.Media variant="icon"><IconCoin /></Empty.Media>
							<Empty.Title>{m.ai_spend_none()}</Empty.Title>
						</Empty.Header>
					</Empty.Root>
				{:else}
					<Table.Root>
						<Table.Header>
							<Table.Row>
								<Table.Head>{m.ai_spend_member()}</Table.Head>
								<Table.Head>{m.ai_spend_budget()}</Table.Head>
								<Table.Head>{m.ai_spend_spent()}</Table.Head>
								<Table.Head class="w-40"><span class="sr-only">{m.ai_spend_spent()}</span></Table.Head>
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
											<span class="tabular-nums">{formatUsd(BigInt(member.budgetMicroUsd) * 1000n)}</span>
											{#if member.budgetOverridden}
												<Badge variant="outline">{m.ai_spend_budget_own()}</Badge>
											{/if}
										</div>
									</Table.Cell>
									<Table.Cell class="tabular-nums">{formatUsd(BigInt(member.spentNanoUsd))}</Table.Cell>
									<Table.Cell>
										<Progress value={percentSpent(member.spentNanoUsd, member.budgetMicroUsd)} max={100} />
									</Table.Cell>
									<Table.Cell>
										<div class="flex justify-end gap-2">
											<FormDialog
												action="?/set_budget"
												label={m.ai_spend_set_budget()}
												title={m.ai_spend_set_budget_title({ member: member.name })}
												submit={m.save()}
												fields={{ member_id: member.memberId }}
											>
												{@render budgetField(
													`set-budget-${member.memberId}`,
													microToUsdInput(BigInt(member.budgetMicroUsd))
												)}
											</FormDialog>
											{#if member.budgetOverridden}
												<ConfirmForm
													action="?/clear_budget"
													label={m.ai_spend_clear_budget()}
													title={m.ai_spend_clear_budget_title({ member: member.name })}
													description={m.ai_spend_clear_budget_description()}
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
