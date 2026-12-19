<script lang="ts">
	import { goto } from '$app/navigation';
	import { IconReceipt, IconRepeat } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import type { Platform, RecurringKind, RecurringView } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';
	import { paymentFormPath } from '#lib/paths.js';
	import { deletePayment, paymentList, skipPayment } from '#lib/scheduled.remote.js';

	/**
	 * The Bills or the Subscriptions tab: the recurring payments of `kind`,
	 * of the books the layout's `data` shows. Adding and editing one are
	 * pages of their own.
	 */
	let {
		kind,
		data
	}: {
		kind: RecurringKind;
		data: { all: boolean; platforms: Platform[]; memberId: string };
	} = $props();

	const list = $derived(await paymentList({ all: data.all, kind }));

	let selected = $state<RecurringView | null>(null);
	let recordOpen = $state(false);
	let skipOpen = $state(false);
	let deleteOpen = $state(false);

	const choose = (open: (payment: RecurringView) => void) => (payment: RecurringView) => {
		selected = payment;
		open(payment);
	};
</script>

<div class="flex justify-end">
	<Button href={paymentFormPath(kind)} size="sm">
		{kind === 'bill' ? m.recurring_add_bill() : m.recurring_add_subscription()}
	</Button>
</div>
{#if list.payments.length === 0}
	<Empty.Root class="border border-dashed">
		<Empty.Header>
			<Empty.Media variant="icon">
				{#if kind === 'bill'}<IconReceipt />{:else}<IconRepeat />{/if}
			</Empty.Media>
			<Empty.Title>{kind === 'bill' ? m.recurring_none_bill() : m.recurring_none_subscription()}</Empty.Title>
			<Empty.Description>
				{kind === 'bill' ? m.recurring_none_bill_hint() : m.recurring_none_subscription_hint()}
			</Empty.Description>
		</Empty.Header>
	</Empty.Root>
{:else}
	<PaymentList
		payments={list.payments}
		platforms={data.platforms}
		categories={list.categories}
		currencies={list.currencies}
		memberId={data.memberId}
		schedule
		onrecord={choose(() => (recordOpen = true))}
		onskip={choose(() => (skipOpen = true))}
		onedit={(payment) => goto(paymentFormPath(kind, payment.id))}
		ondelete={choose(() => (deleteOpen = true))}
	/>
{/if}

{#if selected !== null}
	{#key selected.id}
		<RecordDialog payment={selected} currencies={list.currencies} bind:open={recordOpen} />
	{/key}
	<ConfirmForm
		form={skipPayment.for(selected.id)}
		title={m.recurring_skip_title({ name: selected.name })}
		description={m.recurring_skip_description({ day: selected.nextDueOn ?? '' })}
		confirm={m.recurring_skip()}
		variant="default"
		success={() => m.done_payment_skipped()}
		bind:open={skipOpen}
	>
		<input {...skipPayment.for(selected.id).fields.due_on.as('hidden', selected.nextDueOn ?? '')} />
	</ConfirmForm>
	<ConfirmForm
		form={deletePayment.for(selected.id)}
		title={m.recurring_delete_title({ name: selected.name })}
		description={m.recurring_delete_description()}
		confirm={m.delete()}
		success={() => m.done_payment_deleted()}
		bind:open={deleteOpen}
	/>
{/if}
