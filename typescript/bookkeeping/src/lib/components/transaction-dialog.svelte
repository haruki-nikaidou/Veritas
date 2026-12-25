<script lang="ts">
	import FormDialog from '#lib/components/form-dialog.svelte';
	import TransactionFields from '#lib/components/transaction-fields.svelte';
	import type { AccountView, CategoryView, CurrencyView, TransactionView } from '#lib/books.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { FormInstance } from '#lib/remote-form.js';
	import { createTransaction, updateTransaction } from '#lib/transactions.remote.js';

	/** Add a transaction, or edit `transaction`. */
	let {
		accounts,
		categories,
		currencies,
		transaction = null,
		memberId,
		hideInvestment = false,
		label,
		open = $bindable(false)
	}: {
		/** The accounts the member may book on. */
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
		transaction?: TransactionView | null;
		/** The signed-in member. */
		memberId: string;
		/** Leave the investment accounts out of an expense's accounts. */
		hideInvestment?: boolean;
		label?: string | undefined;
		open?: boolean;
	} = $props();

	const update = $derived(transaction === null ? null : updateTransaction.for(transaction.id));
	const save: FormInstance<object> = $derived(update ?? createTransaction);
	const fields = $derived((update ?? createTransaction).fields);
</script>

<FormDialog
	form={save}
	{label}
	kind="primary"
	title={transaction === null ? m.tx_add() : m.tx_edit()}
	submit={m.save()}
	success={() => (transaction === null ? m.done_transaction_created() : m.done_transaction_updated())}
	bind:open
>
	<!-- The dialog's content is made anew each time it opens, from `transaction` (or a blank one). -->
	<TransactionFields {fields} {accounts} {categories} {currencies} {transaction} {memberId} {hideInvestment} />
</FormDialog>
