import { loadPayments, recurringActions } from '#lib/server/recurring.js';
import type { PageServerLoad } from './$types';

export const load: PageServerLoad = (event) => loadPayments(event, 'bill');

export const actions = recurringActions;
