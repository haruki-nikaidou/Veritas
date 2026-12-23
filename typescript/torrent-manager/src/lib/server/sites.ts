import { error } from '@sveltejs/kit';
import { SiteAccountServiceDefinition, type Site } from 'app-protobuf/torrent/api/site_account';
import { m } from '#lib/paraglide/messages.js';
import { required } from '#lib/server/calls.js';
import type { Can } from '#lib/torrents.js';

/** The pages of the private sites are for members who may add torrents: anyone else gets a 403. */
export function requireAdd(can: Can): void {
	if (!can.add && !can.addArbitrary) error(403, m.error_denied());
}

/** The site `id` as its page shows it; a 404 unless an account is set there and it is `usable`. */
export async function configuredSite(
	locals: App.Locals,
	id: string,
	usable: (site: Site) => boolean = () => true
): Promise<{ id: string; name: string }> {
	const { sites } = await required(locals.grpc.api(SiteAccountServiceDefinition).listSites({}));
	const site = sites.find((site) => site.id === id);
	if (site === undefined || !site.configured || !usable(site)) error(404, m.error_not_found());
	return { id: site.id, name: site.name };
}
