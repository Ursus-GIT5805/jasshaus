import { Trick } from "../pkg/tichu_game.js";
import { trick_to_ele } from "./tichu.js";

/// Displays the tricks of the current turn as a pile, with the newest one on top (see game.css)
export class Carpet {
	container: HTMLElement;

	/// The newest trick as JSON, empty if the pile is won
	newest: string = "";
	/// Set by `clean_after`, until the next pile begins
	clear_timer: undefined | number = undefined;

	constructor(container: HTMLElement) {
		this.container = container;
	}

	/// Can be called on every render, only a new trick is added to the pile
	update(trick: Trick) {
		const key = JSON.stringify(trick);
		if (key !== this.newest) {
			// The first trick of the next turn begins a new pile
			if (this.clear_timer !== undefined) this.clean();

			this.container.append(trick_to_ele(trick));
			this.newest = key;
		}
	}

	/// Remove the cards after the delay in ms, unless a new trick is played before.
	/// Calling it again doesn't restart the timer.
	clean_after(delay: number) {
		if (this.clear_timer !== undefined) return;

		this.newest = "";
		this.clear_timer = window.setTimeout(() => this.container.replaceChildren(), delay);
	}

	clean() {
		window.clearTimeout(this.clear_timer);
		this.clear_timer = undefined;
		this.container.replaceChildren();
		this.newest = "";
	}
}
