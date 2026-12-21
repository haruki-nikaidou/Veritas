<script lang="ts">
	import { DescriptionList, DescriptionListItem, Tag, Text, Tile } from 'carbon-components-svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import InvestmentTermsDialog from '#lib/components/investment-terms-dialog.svelte';
	import NoticeDialog from '#lib/components/notice-dialog.svelte';
	import PayoutDialog from '#lib/components/payout-dialog.svelte';
	import {
		accountLabel,
		exponentOf,
		type AccountView,
		type CategoryView,
		type CurrencyView,
		type InvestmentView
	} from '#lib/books.js';
	import { earliestWithdrawal, payoutPrincipal } from '#lib/investments.js';
	import { cancelNotice } from '#lib/investments.remote.js';
	import { investmentKindLabel } from '#lib/labels.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';

	/**
	 * The terms of an account that is an investment, what it is worth, and
	 * what can be done with it while it is open. `accounts` are its owner's.
	 */
	let {
		investment,
		accounts,
		categories,
		currencies
	}: {
		investment: InvestmentView;
		accounts: AccountView[];
		categories: CategoryView[];
		currencies: CurrencyView[];
	} = $props();

	const exponent = $derived(exponentOf(currencies, investment.currency));
	const amount = (minor: number) => formatAmount(minor, investment.currency, exponent);
	const notice = $derived(investment.kind === 'notice_deposit');
	const open = $derived(investment.closedOn === null);
	const payoutAccount = $derived(accounts.find((a) => a.id === investment.payoutAccountId));
	const category = $derived(categories.find((c) => c.id === investment.categoryId));

	/** The terms as label and value, in reading order. */
	const terms = $derived.by(() => {
		const rows: [string, string][] = [
			[m.investment_rate(), m.investment_rate_value({ rate: investment.rate })],
			[m.investment_opened_on(), investment.openedOn]
		];
		if (notice) {
			rows.push(
				[m.investment_min_hold_days(), m.investment_days({ count: investment.minHoldDays })],
				[m.investment_notice_days(), m.investment_days({ count: investment.noticeDays })],
				[m.investment_earliest_withdrawal(), earliestWithdrawal(investment.openedOn, investment.minHoldDays)]
			);
			if (open) {
				rows.push([
					m.investment_pending_withdrawal(),
					investment.payoutOn === null
						? m.investment_no_notice()
						: m.investment_withdrawal_value({ day: investment.payoutOn, amount: amount(payoutPrincipal(investment)) })
				]);
			}
		} else if (investment.payoutOn !== null) {
			rows.push([m.investment_matures_on(), investment.payoutOn]);
		}
		rows.push(
			[m.investment_payout_account(), payoutAccount === undefined ? m.institution_none() : accountLabel(payoutAccount)],
			[m.investment_category(), category?.name ?? m.tx_uncategorized()]
		);
		if (open && investment.payoutOn !== null && investment.payoutInterest !== null) {
			rows.push([
				m.investment_payout_interest(),
				m.investment_interest_estimate({ amount: amount(investment.payoutInterest) })
			]);
		}
		return rows;
	});
</script>

<Tile>
	<div class="card">
		<div class="header">
			<div class="heading">
				<div class="kind">
					<Text tag="span" type="body-compact-01" color="secondary">{investmentKindLabel(investment.kind)}</Text>
					{#if investment.autoRecord}<Tag type="outline" size="sm">{m.recurring_auto_badge()}</Tag>{/if}
					{#if investment.closedOn !== null}
						<Tag type="gray" size="sm">{m.investment_closed_on({ day: investment.closedOn })}</Tag>
					{/if}
				</div>
				<Text tag="h2" type="heading-03">{m.investment_title()}</Text>
			</div>
			{#if open}
				<div class="actions">
					<InvestmentTermsDialog {investment} {accounts} {categories} />
					{#if notice}
						<NoticeDialog {investment} />
					{/if}
					{#if investment.payoutOn !== null}
						<PayoutDialog {investment} {accounts} {currencies} label={m.investment_record_payout()} />
						{#if notice}
							<ConfirmForm
								form={cancelNotice.for(investment.accountId)}
								label={m.investment_cancel_notice()}
								title={m.investment_cancel_notice_title({ name: accountLabel(investment) })}
								description={m.investment_cancel_notice_description({ day: investment.payoutOn })}
								confirm={m.investment_cancel_notice()}
								kind="tertiary"
								success={() => m.done_notice_cancelled()}
							/>
						{/if}
					{/if}
				</div>
			{/if}
		</div>
		<div class="values">
			<div>
				<Text type="helper-text-01" color="secondary">{m.investment_book_value()}</Text>
				<Text type="heading-04" class="amount">{amount(investment.balance)}</Text>
			</div>
			{#if open}
				<div>
					<Text type="helper-text-01" color="secondary">{m.investment_estimated_value()}</Text>
					<Text type="heading-04" class="amount">{amount(investment.balance + investment.accruedInterest)}</Text>
					<Text type="helper-text-01" color="secondary">
						{m.investment_estimated_value_hint({ interest: amount(investment.accruedInterest) })}
					</Text>
				</div>
			{/if}
		</div>
		<DescriptionList layout="horizontal" gap={3}>
			{#each terms as [label, value] (label)}
				<DescriptionListItem term={label}>{value}</DescriptionListItem>
			{/each}
		</DescriptionList>
	</div>
</Tile>

<style>
	.card {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-06);
	}

	.header {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	.kind,
	.actions {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.values {
		display: grid;
		grid-template-columns: repeat(2, minmax(0, 1fr));
		gap: var(--cds-spacing-05);
	}

	.values :global(.amount) {
		font-variant-numeric: tabular-nums;
	}

	@media (max-width: 42rem) {
		.values {
			grid-template-columns: minmax(0, 1fr);
		}
	}
</style>
