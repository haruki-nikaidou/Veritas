<script lang="ts">
	import FormDialog from '#lib/components/form-dialog.svelte';
	import InvestmentTermsFields from '#lib/components/investment-terms-fields.svelte';
	import type { AccountView, CategoryView, InvestmentView } from '#lib/books.js';
	import { payoutAccounts } from '#lib/investments.js';
	import { updateInvestment } from '#lib/investments.remote.js';
	import { m } from '#lib/paraglide/messages.js';

	/** Edit the terms of `investment`, whose kind stays. `accounts` are its owner's. */
	let {
		investment,
		accounts,
		categories,
		open = $bindable(false)
	}: {
		investment: InvestmentView;
		accounts: AccountView[];
		categories: CategoryView[];
		open?: boolean;
	} = $props();

	const update = $derived(updateInvestment.for(investment.accountId));
</script>

<FormDialog
	form={update}
	label={m.investment_edit_terms()}
	title={m.investment_edit_terms()}
	submit={m.save()}
	success={() => m.done_investment_updated()}
	bind:open
>
	<input {...update.fields.kind.as('hidden', investment.kind)} />
	<!-- The dialog's content is made anew each time it opens, from the stored terms. -->
	<InvestmentTermsFields
		fields={update.fields}
		kind={investment.kind}
		payoutAccounts={payoutAccounts(accounts, {
			ownerId: investment.ownerId,
			currency: investment.currency,
			accountId: investment.accountId,
			keep: investment.payoutAccountId
		})}
		{categories}
		rate={investment.rate}
		openedOn={investment.openedOn}
		maturesOn={investment.kind === 'notice_deposit' ? '' : (investment.payoutOn ?? '')}
		payoutAccountId={investment.payoutAccountId ?? ''}
		minHoldDays={investment.minHoldDays}
		noticeDays={investment.noticeDays}
		categoryId={investment.categoryId ?? ''}
		autoRecord={investment.autoRecord}
	/>
</FormDialog>
