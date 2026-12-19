import { loadPayments, recurringActions } from '#lib/server/recurring.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = (event) => loadPayments(event, 'subscription');

export const actions = recurringActions;
