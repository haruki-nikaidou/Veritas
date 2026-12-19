<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconCoins } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PayoutDialog from '#lib/components/payout-dialog.svelte';
	import PayoutList from '#lib/components/payout-list.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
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

{#if list.investments.length === 0}
	<Empty.Root class="border border-dashed">
		<Empty.Header>
			<Empty.Media variant="icon"><IconCoins /></Empty.Media>
			<Empty.Title>{m.investment_none()}</Empty.Title>
			<Empty.Description>{m.investment_none_hint()}</Empty.Description>
		</Empty.Header>
		<Empty.Content>
			<Button href={resolve('/accounts/investments/new')} variant="outline" size="sm">{m.investment_add()}</Button>
		</Empty.Content>
	</Empty.Root>
{:else}
	<div class="flex justify-end">
		<Button href={resolve('/accounts/investments/new')} size="sm">{m.investment_add()}</Button>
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
		variant="default"
		success={() => m.done_notice_cancelled()}
		bind:open={cancelOpen}
	/>
{/if}
