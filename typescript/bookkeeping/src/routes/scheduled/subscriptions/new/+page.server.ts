import { loadPaymentForm, savePayment } from '#lib/server/recurring.js';
import type { Actions, PageServerLoad } from './$types';

export const load: PageServerLoad = (event) => loadPaymentForm(event, 'subscription');

export const actions = { default: savePayment('subscription') } satisfies Actions;
