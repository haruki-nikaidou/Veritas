<script lang="ts">
	import { goto } from '$app/navigation';
	import { Button, EmptyState } from 'carbon-components-svelte';
	import Add from 'carbon-icons-svelte/lib/Add.svelte';
	import Receipt from 'carbon-icons-svelte/lib/Receipt.svelte';
	import Repeat from 'carbon-icons-svelte/lib/Repeat.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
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

<div class="add">
	<Button href={paymentFormPath(kind)} size="small" icon={Add}>
		{kind === 'bill' ? m.recurring_add_bill() : m.recurring_add_subscription()}
	</Button>
</div>
{#if list.payments.length === 0}
	<EmptyState
		size="sm"
		headingLevel={2}
		titleText={kind === 'bill' ? m.recurring_none_bill() : m.recurring_none_subscription()}
		subtitleText={kind === 'bill' ? m.recurring_none_bill_hint() : m.recurring_none_subscription_hint()}
	>
		<svelte:fragment slot="illustration">
			{#if kind === 'bill'}<Receipt size={32} />{:else}<Repeat size={32} />{/if}
		</svelte:fragment>
	</EmptyState>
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
		kind="primary"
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

<style>
	.add {
		display: flex;
		justify-content: flex-end;
	}
</style>
