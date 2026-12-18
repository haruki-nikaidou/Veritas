import { error } from '@sveltejs/kit';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { m } from '#lib/paraglide/messages.js';
import { attempt, field, invalid, required } from '#lib/server/calls.js';
import { currencyView } from '#lib/server/views.js';
import type { Actions, PageServerLoad } from './$types';

/** A rate as CurrencyService takes it: a positive decimal. */
const RATE = /^\d{1,12}(\.\d{1,12})?$/;
const CODE = /^[A-Z]{3}$/;

/** The currencies, for a spend-control holder; CurrencyService checks every change itself. */
export const load: PageServerLoad = async ({ locals, parent }) => {
	const { can } = await parent();
	if (!can.control) error(403, m.error_denied());
	const { currencies } = await required(locals.grpc.api(CurrencyServiceDefinition).listCurrencies({}));
	return { currencies: currencies.map(currencyView), codes: Intl.supportedValuesOf('currency') };
};

/** A rate field; `null` unless a positive decimal. */
function rateOf(data: FormData): string | null {
	const rate = field(data, 'rate').trim();
	return RATE.test(rate) && Number(rate) > 0 ? rate : null;
}

export const actions = {
	/**
	 * Add a currency, its minor unit as many decimals as the currency has;
	 * the first one becomes the base, and its rate is ignored.
	 */
	createCurrency: async ({ locals, request }) => {
		const data = await request.formData();
		const code = field(data, 'code');
		const first = field(data, 'first') === 'true';
		const rate = first ? '1' : rateOf(data);
		if (!CODE.test(code)) return invalid();
		if (rate === null) return invalid(m.error_rate());
		const digits = new Intl.NumberFormat('en', { style: 'currency', currency: code }).resolvedOptions()
			.maximumFractionDigits;
		const exponent = Math.min(4, Math.max(0, digits ?? 0));
		return attempt(async () => {
			await locals.grpc.api(CurrencyServiceDefinition).createCurrency({ code, exponent, rate });
			return { done: 'currency_created' as const };
		});
	},

	setRate: async ({ locals, request }) => {
		const data = await request.formData();
		const rate = rateOf(data);
		if (rate === null) return invalid(m.error_rate());
		return attempt(async () => {
			await locals.grpc.api(CurrencyServiceDefinition).setCurrencyRate({ code: field(data, 'code'), rate });
			return { done: 'rate_set' as const };
		});
	},

	setBase: async ({ locals, request }) => {
		const code = field(await request.formData(), 'code');
		return attempt(async () => {
			await locals.grpc.api(CurrencyServiceDefinition).setBaseCurrency({ code });
			return { done: 'base_set' as const };
		});
	},

	deleteCurrency: async ({ locals, request }) => {
		const code = field(await request.formData(), 'code');
		return attempt(async () => {
			await locals.grpc.api(CurrencyServiceDefinition).deleteCurrency({ code });
			return { done: 'currency_deleted' as const };
		});
	}
} satisfies Actions;
