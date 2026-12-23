<script lang="ts">
	import { resolve } from '$app/paths';
	import { Button, EmptyState } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Money from 'carbon-icons-svelte/lib/Money.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import PayoutDialog from '#lib/components/payout-dialog.svelte';
	import PayoutList from '#lib/components/payout-list.svelte';
	import { accountLabel, type InvestmentView } from '#lib/books.js';
	import { cancelNotice, payoutList } from '#lib/investments.remote.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const list = $derived(await payoutList({ all: data.all }));

	let selected = $state<InvestmentView | null>(null);
	let recordOpen = $state(false);
	let cancelOpen = $state(false);
</script>

<PageTitle parts={[m.scheduled_investments(), m.nav_scheduled()]} />

{#if list.investments.length === 0}
	<EmptyState size="sm" headingLevel={2} titleText={m.investment_none()} subtitleText={m.investment_none_hint()}>
		<svelte:fragment slot="illustration"><Money size={32} /></svelte:fragment>
		<Button href={resolve('/accounts/investments/new')} kind="tertiary" size="small">{m.investment_add()}</Button>
	</EmptyState>
{:else}
	<div class="add">
		<Button href={resolve('/accounts/investments/new')} size="small" icon={Add}>{m.investment_add()}</Button>
	</div>
	<PayoutList
		investments={list.investments}
		currencies={list.currencies}
		memberId={data.memberId}
		onrecord={(investment) => {
			selected = investment;
			recordOpen = true;
		}}
		oncancel={(investment) => {
			selected = investment;
			cancelOpen = true;
		}}
	/>
{/if}

{#if selected !== null}
	{#key selected.accountId}
		<PayoutDialog investment={selected} accounts={list.accounts} currencies={list.currencies} bind:open={recordOpen} />
	{/key}
	<ConfirmForm
		form={cancelNotice.for(selected.accountId)}
		title={m.investment_cancel_notice_title({ name: accountLabel(selected) })}
		description={m.investment_cancel_notice_description({ day: selected.payoutOn ?? '' })}
		confirm={m.investment_cancel_notice()}
		kind="primary"
		success={() => m.done_notice_cancelled()}
		bind:open={cancelOpen}
	/>
{/if}

<style>
	.add {
		display: flex;
		justify-content: flex-end;
	}
</style>
