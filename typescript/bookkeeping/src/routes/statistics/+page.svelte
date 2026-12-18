<script lang="ts">
	import { IconChartBar } from '@tabler/icons-svelte';
	import Icon from '#lib/components/icon.svelte';
	import { Button } from '#lib/components/ui/button/index.js';
	import * as Card from '#lib/components/ui/card/index.js';
	import * as Empty from '#lib/components/ui/empty/index.js';
	import * as Field from '#lib/components/ui/field/index.js';
	import { Input } from '#lib/components/ui/input/index.js';
	import * as Table from '#lib/components/ui/table/index.js';
	import * as Tabs from '#lib/components/ui/tabs/index.js';
	import { exponentOf, type CategoryKind } from '#lib/books.js';
	import { formatAmount } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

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

<div class="overflow-y-auto">
	<div class="mx-auto flex w-full max-w-4xl flex-col gap-6 px-6 py-8 max-sm:px-3 max-sm:py-4">
		<div class="flex flex-wrap items-end justify-between gap-4">
			<h1 class="text-2xl font-semibold">{m.nav_statistics()}</h1>
			<form method="GET" class="flex items-end gap-2">
				<Field.Field class="w-40">
					<Field.FieldLabel for="stats-from">{m.tx_from()}</Field.FieldLabel>
					<Input id="stats-from" name="from" type="month" value={data.from} required />
				</Field.Field>
				<Field.Field class="w-40">
					<Field.FieldLabel for="stats-to">{m.tx_to()}</Field.FieldLabel>
					<Input id="stats-to" name="to" type="month" value={data.to} required />
				</Field.Field>
				<Button type="submit" variant="secondary">{m.tx_filter_apply()}</Button>
			</form>
		</div>

		{#if data.totals.length === 0}
			<Empty.Root class="border border-dashed">
				<Empty.Header>
					<Empty.Media variant="icon"><IconChartBar /></Empty.Media>
					<Empty.Title>{m.stats_none()}</Empty.Title>
				</Empty.Header>
			</Empty.Root>
		{:else}
			<Card.Root>
				<Card.Header>
					<Card.Title><h2>{m.stats_monthly()}</h2></Card.Title>
					{#if data.baseCurrency}<Card.Description>{m.stats_in_base({ code: data.baseCurrency })}</Card.Description>{/if}
				</Card.Header>
				<Card.Content class="flex flex-col gap-3">
					{#each months as [month, sums] (month)}
						<div class="grid grid-cols-[4.5rem_1fr] items-center gap-x-3 gap-y-1 text-sm">
							<span class="row-span-2 tabular-nums text-muted-foreground">{month}</span>
							<div class="flex items-center gap-2">
								<div class="h-3 rounded-sm bg-green-500" style:width={width(sums.income, monthMax)}></div>
								<span class="shrink-0 tabular-nums">{base(sums.income)}</span>
							</div>
							<div class="flex items-center gap-2">
								<div class="h-3 rounded-sm bg-red-500" style:width={width(sums.expense, monthMax)}></div>
								<span class="shrink-0 tabular-nums">{base(sums.expense)}</span>
							</div>
						</div>
					{/each}
					<div class="flex gap-4 pt-2 text-xs text-muted-foreground">
						<span class="flex items-center gap-1"><span class="size-3 rounded-sm bg-green-500"></span>{m.kind_income()}</span>
						<span class="flex items-center gap-1"><span class="size-3 rounded-sm bg-red-500"></span>{m.kind_expense()}</span>
					</div>
				</Card.Content>
			</Card.Root>

			<Card.Root>
				<Card.Header><Card.Title><h2>{m.stats_by_category()}</h2></Card.Title></Card.Header>
				<Card.Content>
					<Tabs.Root bind:value={tab} class="gap-4">
						<Tabs.List class="w-full">
							<Tabs.Trigger value="expense">{m.kind_expense()}</Tabs.Trigger>
							<Tabs.Trigger value="income">{m.kind_income()}</Tabs.Trigger>
						</Tabs.List>
						{#each ['expense', 'income'] as const as kind (kind)}
							{@const { rows, max } = byCategory(kind)}
							<Tabs.Content value={kind} class="flex flex-col gap-2">
								{#each rows as row (row.category?.id ?? '')}
									<div class="grid grid-cols-[minmax(0,12rem)_1fr_auto] items-center gap-3 text-sm">
										<span class="flex min-w-0 items-center gap-2">
											{#if row.category}<Icon icon={row.category.icon} />{/if}
											<span class="truncate">{row.category?.name ?? m.tx_uncategorized()}</span>
										</span>
										<div class="h-3 rounded-sm bg-primary" style:width={width(row.amount, max)}></div>
										<span class="tabular-nums">{base(row.amount)}</span>
									</div>
								{:else}
									<p class="text-sm text-muted-foreground">{m.stats_none()}</p>
								{/each}
							</Tabs.Content>
						{/each}
					</Tabs.Root>
				</Card.Content>
			</Card.Root>

			{#if perCurrency.length > 1}
				<Card.Root>
					<Card.Header><Card.Title><h2>{m.stats_per_currency()}</h2></Card.Title></Card.Header>
					<Card.Content>
						<Table.Root>
							<Table.Header>
								<Table.Row>
									<Table.Head>{m.settings_code()}</Table.Head>
									<Table.Head class="text-end">{m.kind_income()}</Table.Head>
									<Table.Head class="text-end">{m.kind_expense()}</Table.Head>
								</Table.Row>
							</Table.Header>
							<Table.Body>
								{#each perCurrency as [currency, sums] (currency)}
									{@const exponent = exponentOf(data.currencies, currency)}
									<Table.Row>
										<Table.Cell class="font-mono">{currency}</Table.Cell>
										<Table.Cell class="text-end tabular-nums">{formatAmount(sums.income, currency, exponent)}</Table.Cell>
										<Table.Cell class="text-end tabular-nums">{formatAmount(sums.expense, currency, exponent)}</Table.Cell>
									</Table.Row>
								{/each}
							</Table.Body>
						</Table.Root>
					</Card.Content>
				</Card.Root>
			{/if}
		{/if}
	</div>
</div>
