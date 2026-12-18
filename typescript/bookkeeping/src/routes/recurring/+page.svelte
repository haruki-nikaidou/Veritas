<script lang="ts">
	import { IconRepeat } from '@tabler/icons-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import PaymentList from '#lib/components/payment-list.svelte';
	import RecordDialog from '#lib/components/record-dialog.svelte';
	import RecurringDialog from '#lib/components/recurring-dialog.svelte';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import type { RecurringView } from '#lib/books.js';
	import { doneMessage } from '#lib/done.js';
	import { m } from '#lib/paraglide/messages.js';
	import { toastResults } from '#lib/toast.svelte.js';
	import type { PageProps } from './$types';

	let { data, form }: PageProps = $props();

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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-5xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex items-center justify-between gap-4">
			<h1 class="text-2xl font-semibold">{m.nav_recurring()}</h1>
			<RecurringDialog
				label={m.recurring_add()}
				accounts={data.accounts}
				categories={data.categories}
				currencies={data.currencies}
				platforms={data.platforms}
			/>
		</div>
		{#if data.payments.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><IconRepeat /></Empty.Media>
					<Empty.Title>{m.recurring_none()}</Empty.Title>
					<Empty.Description>{m.recurring_none_hint()}</Empty.Description>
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
	</div>
</div>

{#if selected !== null}
	{#key selected.id}
		<RecordDialog payment={selected} currencies={data.currencies} bind:open={recordOpen} />
		<RecurringDialog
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
