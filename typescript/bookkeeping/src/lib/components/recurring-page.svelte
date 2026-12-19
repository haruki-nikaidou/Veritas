<script lang="ts">
	import { IconReceipt, IconRepeat } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
	import RecurringDialog from '#lib/components/recurring-dialog.svelte';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import type {
		AccountView,
		CategoryView,
		CurrencyView,
		Platform,
		RecurringKind,
		RecurringView
	} from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';

	/** The Bills or the Subscriptions tab: the recurring payments of `kind`, and adding one. */
	let {
		kind,
		data,
		form
	}: {
		kind: RecurringKind;
		data: {
			payments: RecurringView[];
			accounts: AccountView[];
			categories: CategoryView[];
			currencies: CurrencyView[];
			platforms: Platform[];
			memberId: string;
		};
		form: object | null | undefined;
	} = $props();

	toastResults(() => form, doneMessage);

	let selected = $state<RecurringView | null>(null);
	let recordOpen = $state(false);
	let skipOpen = $state(false);
	let editOpen = $state(false);
	let deleteOpen = $state(false);

	const choose = (open: (payment: RecurringView) => void) => (payment: RecurringView) => {
		selected = payment;
		open(payment);
	};
</script>

<div class="flex justify-end">
	<RecurringDialog
		{kind}
		label={kind === 'bill' ? m.recurring_add_bill() : m.recurring_add_subscription()}
		accounts={data.accounts}
		categories={data.categories}
		currencies={data.currencies}
		platforms={data.platforms}
	/>
</div>
{#if data.payments.length === 0}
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
		payments={data.payments}
		platforms={data.platforms}
		categories={data.categories}
		currencies={data.currencies}
		memberId={data.memberId}
		schedule
		onrecord={choose(() => (recordOpen = true))}
		onskip={choose(() => (skipOpen = true))}
		onedit={choose(() => (editOpen = true))}
		ondelete={choose(() => (deleteOpen = true))}
	/>
{/if}

{#if selected !== null}
	{#key selected.id}
		<RecordDialog payment={selected} currencies={data.currencies} bind:open={recordOpen} />
		<RecurringDialog
			{kind}
			payment={selected}
			accounts={data.accounts}
			categories={data.categories}
			currencies={data.currencies}
			platforms={data.platforms}
			bind:open={editOpen}
		/>
	{/key}
	<ConfirmForm
		action="?/skip"
		title={m.recurring_skip_title({ name: selected.name })}
		description={m.recurring_skip_description({ day: selected.nextDueOn ?? '' })}
		confirm={m.recurring_skip()}
		variant="default"
		fields={{ id: selected.id, due_on: selected.nextDueOn ?? '' }}
		bind:open={skipOpen}
	/>
	<ConfirmForm
		action="?/delete"
		title={m.recurring_delete_title({ name: selected.name })}
		description={m.recurring_delete_description()}
		confirm={m.delete()}
		fields={{ id: selected.id }}
		bind:open={deleteOpen}
	/>
{/if}
