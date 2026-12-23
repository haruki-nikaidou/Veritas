<script lang="ts">
	import { ContainedList, ContainedListItem, PasswordInput, Tag } from 'carbon-components-svelte';
	import Locked from 'carbon-icons-svelte/lib/Locked.svelte';
	import ConfirmForm from '#lib/components/confirm-form.svelte';
	import FormDialog from '#lib/components/form-dialog.svelte';
	import PageTitle from '#lib/components/page-title.svelte';
	import SettingsTile from '#lib/components/settings-tile.svelte';
	import { m } from '#lib/paraglide/messages.js';
	import { removeSiteAccount, setSiteAccount, sites } from '#lib/sites.remote.js';

	const list = $derived(await sites());

	/** What signs in at each site, and where to find it. */
	const SECRETS: Partial<Record<string, { label: () => string; hint: () => string }>> = {
		u2: { label: m.site_secret_u2, hint: m.site_secret_u2_hint }
	};
</script>

<PageTitle parts={[m.settings_pt(), m.nav_settings()]} />

<SettingsTile title={m.settings_pt()} description={m.settings_pt_description()}>
	<ContainedList labelText={m.settings_pt()} hideLabel>
		{#each list as site (site.id)}
			{@const set = setSiteAccount.for(site.id)}
			{@const remove = removeSiteAccount.for(site.id)}
			<ContainedListItem icon={Locked}>
				<!-- Not in Carbon's `action` slot, which would lay the buttons over a long name. -->
				<div class="site">
					<span class="name">
						{site.name}
						<Tag size="sm" type={site.configured ? 'green' : 'outline'}>
							{site.configured ? m.site_configured() : m.site_not_configured()}
						</Tag>
					</span>
					<div class="actions">
						<FormDialog
							form={set}
							label={site.configured ? m.site_replace() : m.site_set()}
							title={m.site_set_title({ site: site.name })}
							description={m.site_set_description({ site: site.name })}
							submit={m.save()}
							success={() => m.site_saved()}
							kind="ghost"
						>
							<input {...set.fields.site.as('hidden', site.id)} />
							<PasswordInput
								id="site-secret-{site.id}"
								labelText={SECRETS[site.id]?.label() ?? m.site_secret()}
								helperText={SECRETS[site.id]?.hint() ?? ''}
								{...set.fields._secret.as('password')}
								showPasswordLabel={m.site_secret_show()}
								hidePasswordLabel={m.site_secret_hide()}
								required
								maxlength={4096}
								autocomplete="off"
								spellcheck={false}
							/>
						</FormDialog>
						{#if site.configured}
							<ConfirmForm
								form={remove}
								label={m.site_remove()}
								title={m.site_remove_title({ site: site.name })}
								description={m.site_remove_description({ site: site.name })}
								success={() => m.site_removed()}
								kind="danger-ghost"
							>
								<input {...remove.fields.site.as('hidden', site.id)} />
							</ConfirmForm>
						{/if}
					</div>
				</div>
			</ContainedListItem>
		{/each}
	</ContainedList>
</SettingsTile>

<style>
	/* Short of room for the name, the actions go to a line of their own. */
	.site {
		display: flex;
		flex-wrap: wrap;
		align-items: center;
		justify-content: flex-end;
		gap: var(--cds-spacing-05);
	}

	.name {
		display: flex;
		flex: 1 1 8rem;
		align-items: center;
		gap: var(--cds-spacing-03);
		min-width: 0;
	}

	/* The block margin keeps a one-line item at Carbon's height: its padding makes room for the buttons. */
	.actions {
		display: flex;
		flex-shrink: 0;
		gap: var(--cds-spacing-02);
		margin-block: calc(-1 * var(--cds-spacing-03));
	}
</style>
