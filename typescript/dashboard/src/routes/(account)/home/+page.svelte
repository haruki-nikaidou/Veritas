<script lang="ts">
	import { resolve } from '$app/paths';
	import { formatBytes, percentUsed } from '#lib/bytes.js';
	import Deferred from '#lib/components/deferred.svelte';
	import LaunchableApps from '#lib/components/launchable-apps.svelte';
	import * as Card from '#lib/components/ui/card/index.js';
	import { Progress } from '#lib/components/ui/progress/index.js';
	import { formatTokens, formatUsd } from '#lib/money.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();

	type Usage = NonNullable<Awaited<NonNullable<typeof data.usage>>>;

	/** The share of the budget spent, in percent, at most 100. */
	function percentSpent(usage: Usage): number {
		const budgetNano = Number(usage.budgetMicroUsd) * 1000;
		return Math.min(100, (Number(usage.spentNanoUsd) / budgetNano) * 100);
	}

	function total(usage: Usage, count: 'requests' | 'inputTokens' | 'outputTokens'): bigint {
		return usage.models.reduce((sum, row) => sum + BigInt(row[count]), 0n);
	}
</script>

<div class="flex flex-col gap-8">
	<h1 class="text-2xl font-semibold">{m.home_title()}</h1>

	<section class="flex flex-col gap-4">
		<div class="flex flex-wrap items-center gap-3">
			<h2 class="text-xl font-semibold">{m.home_apps()}</h2>
			<a href={resolve('/(account)/account/apps')} class="ms-auto text-sm underline-offset-4 hover:underline">
				{m.home_apps_manage()}
			</a>
		</div>
		<LaunchableApps applications={data.applications} />
	</section>

	{#if data.usage !== null}
		<section class="flex flex-col gap-4">
			<h2 class="text-xl font-semibold">{m.home_ai()}</h2>
			<Deferred value={data.usage} rows={2}>
				{#snippet children(usage)}
					<Card.Root>
						<Card.Content class="flex flex-col gap-4">
							{#if usage === null || BigInt(usage.budgetMicroUsd) === 0n}
								<p>{m.home_ai_no_budget()}</p>
							{:else}
								<div class="flex flex-col gap-2">
									<p>
										{m.home_ai_spent({
											spent: formatUsd(BigInt(usage.spentNanoUsd)),
											budget: formatUsd(BigInt(usage.budgetMicroUsd) * 1000n)
										})}
									</p>
									<Progress value={percentSpent(usage)} max={100} />
								</div>
							{/if}
							{#if usage === null || usage.models.length === 0}
								<p class="text-sm text-muted-foreground">{m.home_ai_none()}</p>
							{:else}
								<p class="text-sm text-muted-foreground">
									{m.home_ai_tokens({
										input: formatTokens(total(usage, 'inputTokens')),
										output: formatTokens(total(usage, 'outputTokens'))
									})}
									·
									{m.home_ai_requests({ count: total(usage, 'requests').toString() })}
								</p>
								<ul class="flex flex-col gap-1 text-sm">
									{#each usage.models.slice(0, 3) as row (`${row.provider}/${row.model}`)}
										<li class="flex gap-2">
											<span class="truncate">{row.provider} / {row.model}</span>
											<span class="ms-auto tabular-nums">{formatUsd(BigInt(row.costNanoUsd))}</span>
										</li>
									{/each}
								</ul>
							{/if}
						</Card.Content>
					</Card.Root>
				{/snippet}
			</Deferred>
		</section>
	{/if}

	{#await data.storage then storage}
		{#if storage !== null}
			<section class="flex flex-col gap-4">
				<h2 class="text-xl font-semibold">{m.home_storage()}</h2>
				<Card.Root>
					<Card.Content class="flex flex-col gap-4">
						<div class="flex flex-col gap-2">
							<p>
								{m.home_storage_used({
									used: formatBytes(BigInt(storage.usedBytes)),
									limit: formatBytes(BigInt(storage.limitBytes))
								})}
							</p>
							<Progress value={percentUsed(storage.usedBytes, storage.limitBytes)} max={100} />
						</div>
						{#if storage.scopes.length > 0}
							<ul class="flex flex-col gap-1 text-sm">
								{#each storage.scopes.slice(0, 3) as row (row.scope)}
									<li class="flex gap-2">
										<span class="truncate">{row.scope}</span>
										<span class="ms-auto tabular-nums">{formatBytes(BigInt(row.bytes))}</span>
									</li>
								{/each}
							</ul>
						{/if}
					</Card.Content>
				</Card.Root>
			</section>
		{/if}
	{/await}
</div>
