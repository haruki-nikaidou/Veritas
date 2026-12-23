<script lang="ts">
	import type { RemoteFormField } from '$app/server';
	import { Button, DataTable, EmptyState, ProgressBar, Stack, Tag, Text, TextInput } from 'carbon-components-svelte';
	import type { DataTableHeader } from 'carbon-components-svelte/src/DataTable/DataTable.svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Money from 'carbon-icons-svelte/lib/Money.svelte';
	import {
		clearMemberBudget,
		defaultBudget,
		memberSpend,
		setBudgetByUsername,
		setDefaultBudget,
		setMemberBudget
	} from '#lib/ai-spend.remote.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import UsernameField from '#lib/components/username-field.svelte';
	import { formatUsd, microToUsdInput } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import { keepValues } from '#lib/remote-form.js';
	import { toastForm } from '#lib/toast.svelte.js';

	type Member = Awaited<ReturnType<typeof memberSpend>>[number] & { id: string };

	const defaultBudgetMicroUsd = $derived(await defaultBudget());

	toastForm(
		() => setDefaultBudget,
		() => m.ai_spend_default_budget_saved()
	);

	/** The share of `budgetMicroUsd` spent, in percent, at most 100; a zero budget is used up. */
	function percentSpent(spentNanoUsd: string, budgetMicroUsd: string): number {
		const budgetNano = Number(budgetMicroUsd) * 1000;
		return budgetNano === 0 ? 100 : Math.min(100, (Number(spentNanoUsd) / budgetNano) * 100);
	}

	const headers: DataTableHeader<Member>[] = $derived([
		{ key: 'name', value: m.ai_spend_member() },
		{ key: 'budgetMicroUsd', value: m.ai_spend_budget() },
		{ key: 'spentNanoUsd', value: m.ai_spend_spent() },
		{ key: 'progress', empty: true, value: m.ai_spend_spent(), width: '10rem' },
		{ key: 'actions', empty: true, value: m.actions() }
	]);
</script>

<PageTitle parts={[m.ai_nav_spend(), m.admin_ai_agent()]} />

{#snippet budgetField(id: string, field: RemoteFormField<string>, value: string)}
	<TextInput
		{id}
		{...field.as('text', value)}
		labelText={m.ai_spend_budget()}
		helperText={m.ai_spend_budget_hint()}
		inputmode="decimal"
		pattern={'\\d+(\\.\\d{1,6})?'}
		required
	/>
{/snippet}

<Stack gap={9}>
	<Stack gap={2}>
		<Text tag="h2" type="heading-03">{m.ai_nav_spend()}</Text>
		<Text color="secondary">{m.ai_spend_page_description()}</Text>
	</Stack>

	<Stack tag="section" gap={5}>
		<Stack gap={2}>
			<Text tag="h3" type="heading-02">{m.ai_spend_default_budget()}</Text>
			<Text type="body-compact-01" color="secondary">{m.ai_spend_description()}</Text>
		</Stack>
		<form {...setDefaultBudget.enhance(keepValues)} class="inline-form">
			<div class="amount">
				<TextInput
					id="default-budget"
					{...setDefaultBudget.fields.budget.as('text', microToUsdInput(BigInt(defaultBudgetMicroUsd)))}
					labelText={m.ai_spend_budget()}
					inputmode="decimal"
					pattern={'\\d+(\\.\\d{1,6})?'}
					required
				/>
			</div>
			<Button type="submit" size="field">{m.save()}</Button>
		</form>
		<Text type="helper-text-01" color="helper">{m.ai_spend_default_budget_hint()}</Text>
	</Stack>

	<Stack tag="section" gap={5}>
		<Stack orientation="horizontal" wrap="wrap" justify="space-between" align="center" gap={5}>
			<Text tag="h3" type="heading-02">{m.ai_spend_members()}</Text>
			<FormDialog
				form={setBudgetByUsername}
				label={m.ai_spend_set_budget_for()}
				title={m.ai_spend_set_budget_for()}
				submit={m.save()}
				success={() => m.ai_spend_budget_set()}
				kind="primary"
				size="field"
				icon={Add}
			>
				<UsernameField id="set-budget-for-username" field={setBudgetByUsername.fields.username} />
				{@render budgetField('set-budget-for-budget', setBudgetByUsername.fields.budget, '')}
			</FormDialog>
		</Stack>

		<Deferred value={memberSpend()}>
			{#snippet children(members)}
				{#if members.length === 0}
					<EmptyState size="sm" titleText={m.ai_spend_none()}>
						<svelte:fragment slot="illustration"><Money size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<DataTable
						{headers}
						rows={members.map((member) => ({ ...member, id: member.memberId }))}
						size="short"
					>
						<svelte:fragment slot="cell" let:row let:cell>
							{#if cell.key === 'name'}
								<span class="member">
									<span class="name">{row.name}</span>
									{#if row.username !== null && row.username !== row.name}
										<span class="username">@{row.username}</span>
									{/if}
								</span>
							{:else if cell.key === 'budgetMicroUsd'}
								<Stack orientation="horizontal" wrap="wrap" align="center" gap={3}>
									<span class="num">{formatUsd(BigInt(row.budgetMicroUsd) * 1000n)}</span>
									{#if row.budgetOverridden}
										<Tag size="sm" type="outline">{m.ai_spend_budget_own()}</Tag>
									{/if}
								</Stack>
							{:else if cell.key === 'spentNanoUsd'}
								<span class="num">{formatUsd(BigInt(row.spentNanoUsd))}</span>
							{:else if cell.key === 'progress'}
								<ProgressBar
									value={percentSpent(row.spentNanoUsd, row.budgetMicroUsd)}
									max={100}
									size="sm"
									labelText={m.ai_spend_spent()}
									hideLabel
								/>
							{:else if cell.key === 'actions'}
								{@const setBudget = setMemberBudget.for(row.memberId)}
								<Stack orientation="horizontal" justify="end" gap={3}>
									<FormDialog
										form={setBudget}
										label={m.ai_spend_set_budget()}
										title={m.ai_spend_set_budget_title({ member: row.name })}
										submit={m.save()}
										success={() => m.ai_spend_budget_set()}
										kind="ghost"
									>
										{@render budgetField(
											`set-budget-${row.memberId}`,
											setBudget.fields.budget,
											microToUsdInput(BigInt(row.budgetMicroUsd))
										)}
									</FormDialog>
									{#if row.budgetOverridden}
										<ConfirmForm
											form={clearMemberBudget.for(row.memberId)}
											label={m.ai_spend_clear_budget()}
											title={m.ai_spend_clear_budget_title({ member: row.name })}
											description={m.ai_spend_clear_budget_description()}
											success={() => m.ai_spend_budget_cleared()}
											kind="danger-ghost"
										/>
									{/if}
								</Stack>
							{/if}
						</svelte:fragment>
					</DataTable>
				{/if}
			{/snippet}
		</Deferred>
	</Stack>
</Stack>

<style>
	/* The amount and its save button on one line, the button level with the field. */
	.inline-form {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-05);
	}

	.amount {
		width: 12rem;
	}

	.member {
		display: flex;
		flex-direction: column;
	}

	.name {
		font-weight: var(--cds-heading-compact-01-font-weight);
	}

	.username {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.num {
		font-variant-numeric: tabular-nums;
	}
</style>
