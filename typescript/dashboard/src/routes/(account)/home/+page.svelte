<script lang="ts">
	import { resolve } from '$app/paths';
	import {
		Heading,
		Link,
		ProgressBar,
		Section,
		Stack,
		StructuredList,
		StructuredListBody,
		StructuredListCell,
		StructuredListRow,
		Text,
		Tile
	} from 'carbon-components-svelte';
	import { formatBytes, percentUsed } from '#lib/bytes.js';
	import Deferred from '#lib/components/deferred.svelte';
	import LaunchableApps from '#lib/components/launchable-apps.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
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

	/** The kinds of tokens usage is counted in; none is counted twice. */
	const kinds = [
		{ count: 'cachedInputTokens', label: m.home_ai_tokens_cached_input },
		{ count: 'cacheWriteTokens', label: m.home_ai_tokens_cached_write },
		{ count: 'inputTokens', label: m.home_ai_tokens_input },
		{ count: 'outputTokens', label: m.home_ai_tokens_output }
	] as const;

	function total(usage: Usage, count: 'requests' | (typeof kinds)[number]['count']): bigint {
		return usage.models.reduce((sum, row) => sum + BigInt(row[count]), 0n);
	}
</script>

<PageTitle parts={[m.home_title()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.home_title()}</Heading>

	<Section level={2}>
		<Stack gap={5}>
			<div class="header">
				<Heading type="heading-03">{m.home_apps()}</Heading>
				<Link href={resolve('/(account)/account/apps')}>{m.home_apps_manage()}</Link>
			</div>
			<LaunchableApps applications={data.applications} />
		</Stack>
	</Section>

	{#if data.usage !== null}
		<Section level={2}>
			<Stack gap={5}>
				<Heading type="heading-03">{m.home_ai()}</Heading>
				<Deferred value={data.usage} rows={2}>
					{#snippet children(usage)}
						<Tile>
							<Stack gap={5}>
								{#if usage === null || BigInt(usage.budgetMicroUsd) === 0n}
									<Text>{m.home_ai_no_budget()}</Text>
								{:else}
									<ProgressBar
										value={percentSpent(usage)}
										max={100}
										labelText={m.home_ai_spent({
											spent: formatUsd(BigInt(usage.spentNanoUsd)),
											budget: formatUsd(BigInt(usage.budgetMicroUsd) * 1000n)
										})}
									/>
								{/if}
								{#if usage === null || usage.models.length === 0}
									<Text type="body-compact-01" color="secondary">{m.home_ai_none()}</Text>
								{:else}
									<Stack gap={3}>
										<Text type="body-compact-01" color="secondary">{m.home_ai_tokens()}</Text>
										<dl class="tokens">
											{#each kinds as { count, label } (count)}
												<div>
													<dt>{label()}</dt>
													<dd>{formatTokens(total(usage, count))}</dd>
												</div>
											{/each}
										</dl>
									</Stack>
									<Text type="body-compact-01" color="secondary">
										{m.home_ai_requests({ count: total(usage, 'requests').toString() })}
									</Text>
									<StructuredList condensed flush>
										<StructuredListBody>
											{#each usage.models.slice(0, 3) as row (`${row.provider}/${row.model}`)}
												<StructuredListRow>
													<StructuredListCell>
														<span class="key">{row.provider} / {row.model}</span>
													</StructuredListCell>
													<StructuredListCell>
														<span class="amount">{formatUsd(BigInt(row.costNanoUsd))}</span>
													</StructuredListCell>
												</StructuredListRow>
											{/each}
										</StructuredListBody>
									</StructuredList>
								{/if}
							</Stack>
						</Tile>
					{/snippet}
				</Deferred>
			</Stack>
		</Section>
	{/if}

	{#await data.storage then storage}
		{#if storage !== null}
			<Section level={2}>
				<Stack gap={5}>
					<Heading type="heading-03">{m.home_storage()}</Heading>
					<Tile>
						<Stack gap={5}>
							<ProgressBar
								value={percentUsed(storage.usedBytes, storage.limitBytes)}
								max={100}
								labelText={m.home_storage_used({
									used: formatBytes(BigInt(storage.usedBytes)),
									limit: formatBytes(BigInt(storage.limitBytes))
								})}
							/>
							{#if storage.scopes.length > 0}
								<StructuredList condensed flush>
									<StructuredListBody>
										{#each storage.scopes.slice(0, 3) as row (row.scope)}
											<StructuredListRow>
												<StructuredListCell>
													<span class="key">{row.scope}</span>
												</StructuredListCell>
												<StructuredListCell>
													<span class="amount">{formatBytes(BigInt(row.bytes))}</span>
												</StructuredListCell>
											</StructuredListRow>
										{/each}
									</StructuredListBody>
								</StructuredList>
							{/if}
						</Stack>
					</Tile>
				</Stack>
			</Section>
		{/if}
	{/await}
</Stack>

<style>
	.header {
		display: flex;
		flex-wrap: wrap;
		align-items: baseline;
		justify-content: space-between;
		gap: var(--cds-spacing-05);
	}

	.key {
		overflow-wrap: anywhere;
	}

	.tokens {
		display: grid;
		grid-template-columns: repeat(auto-fit, minmax(7rem, 1fr));
		gap: var(--cds-spacing-05);
		margin: 0;
	}

	.tokens dt {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
	}

	.tokens dd {
		margin: 0;
		font-size: var(--cds-heading-03-font-size);
		font-variant-numeric: tabular-nums;
	}

	.amount {
		display: block;
		text-align: end;
		font-variant-numeric: tabular-nums;
		white-space: nowrap;
	}
</style>
