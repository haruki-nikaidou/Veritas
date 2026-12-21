/**
 * The player's audio menu: a control-bar button with one item per audio
 * track of the file. video.js's own audio button lists the tracks of the
 * loaded master playlist only, which holds the tracks of one codec; this one
 * lists them all and leaves what a choice does to the page.
 */
import type videojs from 'video.js';
import type Component from 'video.js/dist/types/component';
import type Player from 'video.js/dist/types/player';

/** One entry of the menu. */
export interface AudioChoice {
	position: number;
	label: string;
}

/** What this file uses of video.js's `MenuItem`, whose own typings leave it untyped. */
interface MenuItemBase extends Component {
	selected(selected: boolean): void;
	handleClick(event: Event): void;
}

/** What this file uses of video.js's `MenuButton`. */
interface MenuButtonBase extends Component {
	createItems(): MenuItemBase[];
	buildWrapperCSSClass(): string;
	controlText(text?: string): string;
}

type ComponentClass<T> = new (player: Player, options: Record<string, unknown>) => T;

/**
 * A menu button listing `choices`, with `selected` marked; `choose` runs
 * with the position the member picks, which the menu then marks.
 */
export function audioMenuButton(
	vjs: typeof videojs,
	player: Player,
	{ choices, selected, label, choose }: {
		choices: AudioChoice[];
		selected: number;
		label: string;
		choose: (position: number) => void;
	}
): Component {
	const MenuButton = vjs.getComponent('MenuButton') as unknown as ComponentClass<MenuButtonBase>;
	const MenuItem = vjs.getComponent('MenuItem') as unknown as ComponentClass<MenuItemBase>;

	const items: { item: MenuItemBase; position: number }[] = [];
	let current = selected;

	class AudioItem extends MenuItem {
		override handleClick() {
			const chosen = items.find(({ item }) => item === this);
			if (chosen === undefined || chosen.position === current) return;
			current = chosen.position;
			for (const { item, position } of items) item.selected(position === current);
			choose(current);
		}
	}

	class AudioMenuButton extends MenuButton {
		// Called by MenuButton's constructor: only the closure is set up by then.
		override createItems() {
			items.length = 0;
			for (const choice of choices) {
				const item = new AudioItem(player, {
					label: choice.label,
					selectable: true,
					selected: choice.position === current
				});
				items.push({ item, position: choice.position });
			}
			return items.map(({ item }) => item);
		}

		// `vjs-audio-button` gives it video.js's audio icon.
		override buildCSSClass() {
			return `vjs-audio-button ${super.buildCSSClass()}`;
		}

		override buildWrapperCSSClass() {
			return `vjs-audio-button ${super.buildWrapperCSSClass()}`;
		}
	}

	const button = new AudioMenuButton(player, {});
	button.controlText(label);
	return button;
}
