import { error } from '@sveltejs/kit';
import { form, getRequestEvent, query } from '$app/server';
import { CurrencyServiceDefinition } from 'app-protobuf/bookkeeping/api/currency';
import { m } from '#lib/paraglide/messages.js';
import { access } from '#lib/server/access.js';
import { attempt, required } from '#lib/server/calls.js';
import { badValue, field } from '#lib/server/form.js';
import { currencyView } from '#lib/server/views.js';

/** A rate as CurrencyService takes it: a positive decimal. */
const RATE = /^\d{1,12}(\.\d{1,12})?$/;
const CODE = /^[A-Z]{3}$/;

const currencies = () => getRequestEvent().locals.grpc.api(CurrencyServiceDefinition);

/**
 * The currencies and the codes a new one may have, for a spend-control
 * holder; CurrencyService checks every change itself.
 */
export const currencySettings = query(async () => {
	if (!(await access(getRequestEvent().locals)).control) error(403, m.error_denied());
	const { currencies: listed } = await required(currencies().listCurrencies({}));
	return { currencies: listed.map(currencyView), codes: Intl.supportedValuesOf('currency') };
});

/** A form's rate; the form is refused unless it is a positive decimal. */
function rateOf(data: { rate: string }): string {
	const rate = field(data, 'rate').trim();
	return RATE.test(rate) && Number(rate) > 0 ? rate : badValue(m.error_rate());
}

/**
 * Add a currency, its minor unit as many decimals as the currency has;
 * the first one (`first=true`) becomes the base, and its rate is ignored.
 */
export const createCurrency = form('unchecked', async (data: { code: string; first: string; rate: string }) => {
	const code = field(data, 'code');
	if (!CODE.test(code)) badValue();
	const rate = field(data, 'first') === 'true' ? '1' : rateOf(data);
	const digits = new Intl.NumberFormat('en', { style: 'currency', currency: code }).resolvedOptions()
		.maximumFractionDigits;
	const exponent = Math.min(4, Math.max(0, digits ?? 0));
	await attempt(() => currencies().createCurrency({ code, exponent, rate }));
	return { done: 'currency_created' as const };
});

/** Set the rate of the currency `setRate.for(code)`. */
export const setRate = form('unchecked', async (data: { id: string; rate: string }) => {
	const rate = rateOf(data);
	await attempt(() => currencies().setCurrencyRate({ code: field(data, 'id'), rate }));
	return { done: 'rate_set' as const };
});

/** Make the currency `setBase.for(code)` the base. */
export const setBase = form('unchecked', async (data: { id: string }) => {
	await attempt(() => currencies().setBaseCurrency({ code: field(data, 'id') }));
	return { done: 'base_set' as const };
});

/** Delete the currency `deleteCurrency.for(code)`. */
export const deleteCurrency = form('unchecked', async (data: { id: string }) => {
	await attempt(() => currencies().deleteCurrency({ code: field(data, 'id') }));
	return { done: 'currency_deleted' as const };
});
