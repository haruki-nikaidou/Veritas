<script lang="ts">
	import {
		Button,
		EmptyState,
		Tab,
		TabContent,
		Table,
		TableBody,
		TableCell,
		TableHead,
		TableHeader,
		TableRow,
		Tabs,
		Text,
		TextInput,
		Tile
	} from 'carbon-components-svelte';
	import ChartColumn from 'carbon-icons-svelte/lib/ChartColumn.svelte';
	import Icon from '#lib/components/icon.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Page from '#lib/components/page.svelte';
	import { exponentOf, type CategoryKind } from '#lib/books.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	const KINDS: CategoryKind[] = ['expense', 'income'];
	let tab = $state<CategoryKind>('expense');

	const baseExponent = $derived(data.baseCurrency === null ? 0 : exponentOf(data.currencies, data.baseCurrency));
	const base = (amount: number) => (data.baseCurrency === null ? String(amount) : formatAmount(amount, data.baseCurrency, baseExponent));

	/** Income and expense per month, in the base currency, oldest first. */
	const months = $derived.by(() => {
		const byMonth = new Map<string, { income: number; expense: number }>();
		for (const total of data.totals) {
			const month = total.month.slice(0, 7);
			const sums = byMonth.get(month) ?? { income: 0, expense: 0 };
			sums[total.kind === 'income' ? 'income' : 'expense'] += total.baseAmount;
			byMonth.set(month, sums);
		}
		return [...byMonth.entries()].sort(([a], [b]) => a.localeCompare(b));
	});
	const monthMax = $derived(Math.max(1, ...months.flatMap(([, sums]) => [sums.income, sums.expense])));

	/** The top-level categories of `kind` with their children rolled up, by amount; uncategorized last. */
	function byCategory(kind: CategoryKind) {
		const sums = new Map<string | null, number>();
		for (const total of data.totals) {
			if (total.kind !== kind) continue;
			const category = data.categories.find((c) => c.id === total.categoryId);
			const key = category === undefined ? null : (category.parentId ?? category.id);
			sums.set(key, (sums.get(key) ?? 0) + total.baseAmount);
		}
		const rows = [...sums.entries()]
			.map(([id, amount]) => ({ category: data.categories.find((c) => c.id === id) ?? null, amount }))
			.sort((a, b) => (a.category === null ? 1 : b.category === null ? -1 : b.amount - a.amount));
		const max = Math.max(1, ...rows.map((row) => row.amount));
		return { rows, max };
	}

	/** Raw sums per currency and kind: shown when several currencies were used. */
	const perCurrency = $derived.by(() => {
		const sums = new Map<string, { income: number; expense: number }>();
		for (const total of data.totals) {
			const entry = sums.get(total.currency) ?? { income: 0, expense: 0 };
			entry[total.kind === 'income' ? 'income' : 'expense'] += total.amount;
			sums.set(total.currency, entry);
		}
		return [...sums.entries()];
	});

	const width = (amount: number, max: number) => `${Math.max(0, (amount / max) * 100)}%`;
</script>

<PageTitle parts={[m.nav_statistics()]} />

<Page size="lg">
	<div class="title">
		<Text tag="h1" type="heading-05">{m.nav_statistics()}</Text>
		<form method="GET" class="range">
			<div class="month">
				<TextInput id="stats-from" name="from" type="month" value={data.from} labelText={m.tx_from()} required />
			</div>
			<div class="month">
				<TextInput id="stats-to" name="to" type="month" value={data.to} labelText={m.tx_to()} required />
			</div>
			<Button type="submit" kind="secondary" size="field">{m.tx_filter_apply()}</Button>
		</form>
	</div>

	{#if data.totals.length === 0}
		<EmptyState size="sm" headingLevel={2} titleText={m.stats_none()}>
			<svelte:fragment slot="illustration"><ChartColumn size={32} /></svelte:fragment>
		</EmptyState>
	{:else}
		<Tile>
			<div class="card">
				<div class="heading">
					<Text tag="h2" type="heading-03">{m.stats_monthly()}</Text>
					{#if data.baseCurrency}
						<Text type="body-compact-01" color="secondary">{m.stats_in_base({ code: data.baseCurrency })}</Text>
					{/if}
				</div>
				<div class="months">
					{#each months as [month, sums] (month)}
						<div class="month-row">
							<span class="month-label">{month}</span>
							<div class="bar-row">
								<div class="bar income" style:width={width(sums.income, monthMax)}></div>
								<span class="figure">{base(sums.income)}</span>
							</div>
							<div class="bar-row">
								<div class="bar expense" style:width={width(sums.expense, monthMax)}></div>
								<span class="figure">{base(sums.expense)}</span>
							</div>
						</div>
					{/each}
				</div>
				<div class="legend">
					<span><span class="swatch income"></span>{m.kind_income()}</span>
					<span><span class="swatch expense"></span>{m.kind_expense()}</span>
				</div>
			</div>
		</Tile>

		<Tile>
			<div class="card">
				<Text tag="h2" type="heading-03">{m.stats_by_category()}</Text>
				<Tabs
					fullWidth
					bind:selected={() => KINDS.indexOf(tab), (index) => (tab = KINDS[index] ?? 'expense')}
				>
					<Tab label={m.kind_expense()} />
					<Tab label={m.kind_income()} />
					<svelte:fragment slot="content">
						{#each KINDS as kind (kind)}
							{@const { rows, max } = byCategory(kind)}
							<TabContent>
								<div class="categories">
									{#each rows as row (row.category?.id ?? '')}
										<div class="category-row">
											<span class="category">
												{#if row.category}<Icon icon={row.category.icon} />{/if}
												<Text tag="span" type="inherit" lines={1}>{row.category?.name ?? m.tx_uncategorized()}</Text>
											</span>
											<div class="bar total" style:width={width(row.amount, max)}></div>
											<span class="figure">{base(row.amount)}</span>
										</div>
									{:else}
										<Text type="body-compact-01" color="secondary">{m.stats_none()}</Text>
									{/each}
								</div>
							</TabContent>
						{/each}
					</svelte:fragment>
				</Tabs>
			</div>
		</Tile>

		{#if perCurrency.length > 1}
			<Tile>
				<div class="card">
					<Text tag="h2" type="heading-03">{m.stats_per_currency()}</Text>
					<div class="per-currency">
						<Table size="medium">
							<TableHead>
								<TableRow>
									<TableHeader>{m.settings_code()}</TableHeader>
									<TableHeader class="sum">{m.kind_income()}</TableHeader>
									<TableHeader class="sum">{m.kind_expense()}</TableHeader>
								</TableRow>
							</TableHead>
							<TableBody>
								{#each perCurrency as [currency, sums] (currency)}
									{@const exponent = exponentOf(data.currencies, currency)}
									<TableRow>
										<TableCell><Text tag="span" type="code-02">{currency}</Text></TableCell>
										<TableCell class="sum">{formatAmount(sums.income, currency, exponent)}</TableCell>
										<TableCell class="sum">{formatAmount(sums.expense, currency, exponent)}</TableCell>
									</TableRow>
								{/each}
							</TableBody>
						</Table>
					</div>
				</div>
			</Tile>
		{/if}
	{/if}
</Page>

<style>
	.title {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.range {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-end;
		gap: var(--cds-spacing-03);
	}

	.month {
		inline-size: 10rem;
	}

	.card {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-05);
	}

	.heading {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-02);
	}

	.months,
	.categories {
		display: flex;
		flex-direction: column;
		gap: var(--cds-spacing-04);
		font-size: var(--cds-body-compact-01-font-size);
	}

	.categories {
		gap: var(--cds-spacing-03);
		padding-block-start: var(--cds-spacing-05);
	}

	.month-row {
		display: grid;
		grid-template-columns: 4.5rem minmax(0, 1fr);
		align-items: center;
		gap: var(--cds-spacing-02) var(--cds-spacing-04);
	}

	.month-label {
		grid-row: span 2;
		color: var(--cds-text-secondary);
		font-variant-numeric: tabular-nums;
	}

	.bar-row {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
	}

	.category-row {
		display: grid;
		grid-template-columns: minmax(0, 12rem) minmax(0, 1fr) auto;
		align-items: center;
		gap: var(--cds-spacing-04);
	}

	.category {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-inline-size: 0;
	}

	.bar {
		block-size: var(--cds-spacing-04);
	}

	.figure {
		flex-shrink: 0;
		font-variant-numeric: tabular-nums;
	}

	.income {
		background-color: var(--cds-support-success);
	}

	.expense {
		background-color: var(--cds-support-error);
	}

	.total {
		background-color: var(--cds-interactive);
	}

	.legend {
		display: flex;
		gap: var(--cds-spacing-05);
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.legend > span {
		display: flex;
		align-items: center;
		gap: var(--cds-spacing-02);
	}

	.swatch {
		inline-size: var(--cds-spacing-04);
		block-size: var(--cds-spacing-04);
	}

	.per-currency :global(.sum) {
		text-align: end;
		font-variant-numeric: tabular-nums;
	}

	.per-currency :global(th.sum .bx--table-header-label) {
		justify-content: flex-end;
		text-align: end;
	}
</style>
