import { reference } from '#lib/server/books.js';
import { CategoryKind } from 'app-protobuf/bookkeeping/api/common';
import { StatisticsServiceDefinition } from 'app-protobuf/bookkeeping/api/statistics';
import type { CategoryKind as Kind } from '#lib/books.js';
import { required } from '#lib/server/calls.js';
import { addMonths, lastDayOf, MONTH, today } from '#lib/server/dates.js';
import { nameOf } from '#lib/server/views.js';
import type { PageServerLoad } from './$types';

/**
 * Monthly sums from `from` to `to` (`YYYY-MM`, inclusive), the last 12
 * months by default; StatisticsService refuses spans over 36 months.
 */
export const load: PageServerLoad = async ({ locals, parent, url }) => {
	const { all } = await parent();
	const current = today().slice(0, 7);
	const queried = (name: string) => {
		const value = url.searchParams.get(name) ?? '';
		return MONTH.test(value) ? value : null;
	};
	const to = queried('to') ?? current;
	const from = queried('from') ?? addMonths(to, -11);
	const [statistics, books] = await Promise.all([
		required(
			locals.grpc.api(StatisticsServiceDefinition).getStatistics({ all, from: `${from}-01`, to: lastDayOf(to) })
		),
		reference(locals)
	]);
	return {
		from,
		to,
		baseCurrency: statistics.baseCurrency || null,
		totals: statistics.totals.map((total) => ({
			month: total.month,
			kind: nameOf<Kind>(CategoryKind, total.kind),
			categoryId: total.categoryId ?? null,
			currency: total.currency,
			amount: Number(total.amount),
			baseAmount: Number(total.baseAmount)
		})),
		...books
	};
};
