<script lang="ts">
	import { ContainedList, ContainedListItem, EmptyState, Heading, Section, Stack, Tag, Text } from 'carbon-components-svelte';
	import CertificateCheck from 'carbon-icons-svelte/lib/CertificateCheck.svelte';
	import { formatDate } from '#lib/admin.js';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import Deferred from '#lib/components/deferred.svelte';
	import LaunchableApps from '#lib/components/launchable-apps.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { consents, launchableApplications, revokeConsent } from '#lib/portal.remote.js';
</script>

<PageTitle parts={[m.apps_title()]} />

<Stack gap={7}>
	<Heading type="heading-04">{m.apps_title()}</Heading>

	<LaunchableApps applications={launchableApplications()} />

	<Section level={2}>
		<Stack gap={5}>
			<Stack gap={3}>
				<Heading type="heading-03">{m.apps_consents()}</Heading>
				<Text color="secondary">{m.apps_consents_hint()}</Text>
			</Stack>
			<Deferred value={consents()} rows={3}>
				{#snippet children(consents)}
					{#if consents.length === 0}
						<EmptyState size="sm" titleText={m.apps_consents_none()}>
							<svelte:fragment slot="illustration"><CertificateCheck size={32} /></svelte:fragment>
						</EmptyState>
					{:else}
						<ContainedList>
							{#each consents as consent (consent.applicationId)}
								<ContainedListItem icon={CertificateCheck}>
									<div class="item">
										<div class="info">
											<Stack gap={3}>
												<span class="title">{consent.applicationName}</span>
												{#if consent.grantedAt}
													<Text type="body-compact-01" color="secondary">
														{m.apps_granted_on({ date: formatDate(consent.grantedAt) })}
													</Text>
												{/if}
												<div class="scopes">
													{#each consent.scopes as scope (scope)}
														<Tag size="sm" type="outline">{scope}</Tag>
													{/each}
												</div>
											</Stack>
										</div>
										<ConfirmForm
											form={revokeConsent.for(consent.applicationId)}
											label={m.apps_revoke()}
											title={m.apps_revoke_title({ application: consent.applicationName })}
											description={m.apps_revoke_description()}
											success={() => m.apps_revoked()}
										/>
									</div>
								</ContainedListItem>
							{/each}
						</ContainedList>
					{/if}
				{/snippet}
			</Deferred>
		</Stack>
	</Section>
</Stack>

<style>
	/* Carbon's item action slot fits one icon button: text buttons sit beside the text, below it when narrow. */
	.item {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: space-between;
		gap: var(--cds-spacing-04);
	}

	.info {
		flex: 1 1 15rem;
		min-width: 0;
	}

	.title {
		font-size: var(--cds-heading-compact-01-font-size);
		font-weight: var(--cds-heading-compact-01-font-weight);
		line-height: var(--cds-heading-compact-01-line-height);
		overflow-wrap: anywhere;
	}

	.scopes {
		display: flex;
		flex-wrap: wrap;
		gap: var(--cds-spacing-02);
	}
</style>
