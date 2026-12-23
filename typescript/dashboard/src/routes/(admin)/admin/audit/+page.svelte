<script lang="ts">
	import { Button, EmptyState, Heading, Stack, TextInput } from 'carbon-components-svelte';
	import Filter from 'carbon-icons-svelte/lib/Filter.svelte';
	import SearchLocate from 'carbon-icons-svelte/lib/SearchLocate.svelte';
	import { AUDIT_ACTIONS } from '#lib/audit.js';
	import AuditTable from '#lib/components/audit-table.svelte';
	import DateTimePicker from '#lib/components/date-time-picker.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import FormAlert from '#lib/components/form-alert.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import Pager from '#lib/components/pager.svelte';
	import UsernameCombobox from '#lib/components/username-combobox.svelte';
	import { formErrorMessage } from '#lib/form-error.js';
	import { m } from '#lib/paraglide/messages.js';
	import type { PageProps } from './$types';

	let { data }: PageProps = $props();
</script>

<PageTitle parts={[m.admin_audit(), m.nav_admin()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.admin_audit()}</Heading>

	<Stack gap={4}>
		<form method="GET" class="filter">
			<div class="field">
				<TextInput
					id="action"
					name="action"
					labelText={m.audit_action()}
					list="audit-actions"
					value={data.filter.action}
					placeholder={m.audit_filter_action_hint()}
					autocomplete="off"
					spellcheck="false"
				/>
				<datalist id="audit-actions">
					{#each AUDIT_ACTIONS as action (action)}
						<option value={action}></option>
					{/each}
				</datalist>
			</div>
			<div class="field">
				<UsernameCombobox
					id="actor"
					name="actor"
					labelText={m.audit_actor()}
					value={data.filter.actor}
					placeholder={m.audit_filter_anyone()}
					hint={m.audit_filter_who_hint()}
					freeform
				/>
			</div>
			<div class="field">
				<UsernameCombobox
					id="subject"
					name="subject"
					labelText={m.audit_subject()}
					value={data.filter.subject}
					placeholder={m.audit_filter_anyone()}
					hint={m.audit_filter_who_hint()}
					freeform
				/>
			</div>
			<div class="field wide">
				<DateTimePicker id="since" name="since" labelText={m.audit_filter_since()} value={data.filter.since} />
			</div>
			<div class="field wide">
				<DateTimePicker id="until" name="until" labelText={m.audit_filter_until()} value={data.filter.until} />
			</div>
			<div class="submit">
				<Button type="submit" kind="tertiary" icon={Filter}>{m.audit_filter_submit()}</Button>
			</div>
		</form>
		<p class="secondary">{m.audit_filter_hint()}</p>
	</Stack>

	<Deferred value={data.listing}>
		{#snippet children({ problem, records, nextPage })}
			<Stack gap={5}>
				{#if problem !== null}
					<FormAlert issues={[{ message: formErrorMessage({ error: problem }), path: [] }]} />
				{:else if records.length === 0}
					<EmptyState size="sm" titleText={m.audit_none()}>
						<svelte:fragment slot="illustration"><SearchLocate size={32} /></svelte:fragment>
					</EmptyState>
				{:else}
					<AuditTable {records} showSubjects />
				{/if}
				<Pager next={nextPage} />
			</Stack>
		{/snippet}
	</Deferred>
</Stack>

<style>
	/* Fields line up under their labels; the hints below them differ in height. */
	.filter {
		display: flex;
		flex-wrap: wrap;
		align-items: flex-start;
		gap: var(--cds-spacing-05);
	}

	/* Each filter takes its share of the row, and a row of its own on a narrow screen. */
	.field {
		flex: 1 1 14rem;
		min-width: 0;
	}

	.field.wide {
		flex-basis: 20rem;
	}

	/* Level with the fields, below their labels. */
	.submit {
		margin-block-start: var(--cds-spacing-06);
	}

	.secondary {
		color: var(--cds-text-secondary);
		font-size: var(--cds-helper-text-01-font-size);
		line-height: var(--cds-helper-text-01-line-height);
	}
</style>
