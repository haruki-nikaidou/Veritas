import { form, getRequestEvent, query } from '$app/server';
import { RegisterMode, SiteSettingsServiceDefinition } from 'app-protobuf/membership/api/site';
import { refusedForm, required } from '#lib/server/admin.js';
import { checked, field, refuse } from '#lib/server/form.js';

/**
 * The site's settings, for the admin console's site page.
 * SiteSettingsService checks every call.
 */

const REGISTER_MODES = {
	public_available: RegisterMode.PUBLIC_AVAILABLE,
	only_invited: RegisterMode.ONLY_INVITED,
	close: RegisterMode.CLOSE
} as const;

type RegisterModeName = keyof typeof REGISTER_MODES;

const sites = () => getRequestEvent().locals.grpc.api(SiteSettingsServiceDefinition);

/** The site's settings. */
export const siteSettings = query(async () => {
	const settings = await required(sites().getSiteSettings({}));
	const mode = (Object.keys(REGISTER_MODES) as RegisterModeName[]).find(
		(name) => REGISTER_MODES[name] === settings.registerMode
	);
	return {
		siteName: settings.siteName,
		siteDescription: settings.siteDescription,
		registerMode: mode ?? null,
		defaultLocale: settings.defaultLocale,
		webOrigin: settings.webOrigin
	};
});

/** Replace every setting; moving the web origin takes `confirm_origin`. */
export const updateSiteSettings = form(
	'unchecked',
	async (data: {
		site_name: string;
		site_description: string;
		register_mode: string;
		default_locale: string;
		web_origin: string;
		confirm_origin: boolean;
	}) => {
		const mode = field(data, 'register_mode');
		if (!(mode in REGISTER_MODES)) refuse({ error: 'invalid' });
		const webOrigin = field(data, 'web_origin').trim();
		try {
			const current = await sites().getSiteSettings({});
			if (webOrigin !== current.webOrigin && !checked(data, 'confirm_origin')) {
				refuse({ error: 'confirm_origin' });
			}
			await sites().updateSiteSettings({
				settings: {
					siteName: field(data, 'site_name').trim(),
					siteDescription: field(data, 'site_description').trim(),
					registerMode: REGISTER_MODES[mode as RegisterModeName],
					defaultLocale: field(data, 'default_locale').trim(),
					webOrigin
				}
			});
		} catch (e) {
			refusedForm(e);
		}
		return { done: 'saved' as const };
	}
);
