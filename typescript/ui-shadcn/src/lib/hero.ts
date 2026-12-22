/**
 * bits-ui → HeroUI state attributes. HeroUI's stylesheets select the attributes React Aria
 * renders (`data-selected="true"`, `data-entering="true"`); bits-ui renders others
 * (`data-state="checked"`, `data-state="open"`). Spread the result on the element a bits-ui
 * `child` snippet draws.
 */
type Props = Record<string, unknown>;

const flag = (on: boolean) => (on ? "true" : undefined);

/** Selection, highlight and disabled state: controls, items and tabs. */
export function heroState<T extends Props>(props: T) {
	const state = props["data-state"];
	const checked = props["aria-checked"];
	return {
		...props,
		"data-selected": flag(
			state === "checked" ||
				state === "active" ||
				state === "on" ||
				checked === "true" ||
				props["aria-selected"] === "true"
		),
		"data-indeterminate": flag(state === "indeterminate" || checked === "mixed"),
		"data-hovered": flag(props["data-highlighted"] !== undefined),
		"data-disabled": flag(props["data-disabled"] !== undefined),
	};
}

/**
 * Enter and exit animation and placement: floating and modal content. Every state but
 * `closed` counts as open: tooltips report `delayed-open` and `instant-open`.
 */
export function heroOverlay<T extends Props>(props: T) {
	const state = props["data-state"];
	return {
		...props,
		"data-entering": flag(typeof state === "string" && state !== "closed"),
		"data-exiting": flag(state === "closed"),
		"data-placement": props["data-side"] ?? props["data-placement"],
	};
}
