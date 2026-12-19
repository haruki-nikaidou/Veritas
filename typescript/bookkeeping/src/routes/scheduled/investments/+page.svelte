<script lang="ts">
	import { resolve } from '$app/paths';
	import { IconCoins } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PayoutDialog from '#lib/components/payout-dialog.svelte';
	import PayoutList from '#lib/components/payout-list.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import { accountLabel, type InvestmentView } from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

	toastResults(() => form, doneMessage);

	let selected = $state<InvestmentView | null>(null);
	let recordOpen = $state(false);
	let cancelOpen = $state(false);
</script>

{#if data.investments.length === 0}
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
		investments={data.investments}
		currencies={data.currencies}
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
		<PayoutDialog investment={selected} accounts={data.accounts} currencies={data.currencies} bind:open={recordOpen} />
	{/key}
	<ConfirmForm
		action="?/cancelNotice"
		title={m.investment_cancel_notice_title({ name: accountLabel(selected) })}
		description={m.investment_cancel_notice_description({ day: selected.payoutOn ?? '' })}
		confirm={m.investment_cancel_notice()}
		variant="default"
		fields={{ id: selected.accountId }}
		bind:open={cancelOpen}
	/>
{/if}
