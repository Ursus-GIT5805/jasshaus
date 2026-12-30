import { PlayerID } from "./wshandler.js";

export type CarpetCard<Card> = {
	card: Card;
	plr_id: PlayerID;
	is_best: boolean;
};

export class Carpet<Card> {
	total_player: number = 1;
	rotate: number = 0;

	container: HTMLElement;
	content_handler: (card: Card) => HTMLElement;

	radiusX: number = 100;
	radiusY: number = 100;

	/// The currently displayed cards as JSON
	shown: string[] = [];

	constructor(content_handler: (card: Card) => HTMLElement) {
		this.container = document.getElementById("carpet")!;
		this.content_handler = content_handler;
	}

	setup(num_players: number, own_player: PlayerID) {
		this.total_player = num_players;
		this.rotate = Math.PI / 2.0 + 2.0 * Math.PI * (own_player / num_players);
		this.clean();
	}

	setDropAction(callback: (card: Card) => void) {
		this.container.ondragenter = (e: MouseEvent) => {
			e.preventDefault();
			this.container.classList.add("DragOver");
		};
		this.container.ondragleave = (e: MouseEvent) => {
			let rt = e.relatedTarget as HTMLElement;
			if (this.container.contains(rt)) return;

			this.container.classList.remove("DragOver");
		};

		this.container.ondragover = (e) => e.preventDefault();
		this.container.ondrop = (e) => {
			e.preventDefault(); // Firefox could open the image of the card
			this.container.classList.remove("DragOver");

			let data = e.dataTransfer?.getData("card");
			if (!data) return;

			let obj = JSON.parse(data) as Card;
			callback(obj);
		};
	}

	/// Display the given cards. Cards which are already there stay untouched.
	update(cards: CarpetCard<Card>[]) {
		const keys = cards.map((entry) => JSON.stringify(entry.card));
		const is_continued = this.shown.every((key, i) => key === keys[i]);
		if (!is_continued) this.clean();

		const new_cards = cards.slice(this.shown.length);
		for (const entry of new_cards) this.appendCard(entry.card, entry.plr_id);
		this.shown = keys;

		Array.from(this.container.children).forEach((ele, i) => {
			ele.classList.toggle("BestCard", cards[i].is_best);
		});
	}

	private appendCard(card: Card, player: PlayerID) {
		let ele = this.content_handler(card);

		let angle = this.rotate - ((2 * Math.PI) / this.total_player) * player;

		let x = -50 + Math.cos(angle) * this.radiusX;
		let y = -50 + Math.sin(angle) * this.radiusY;

		ele.style.transform = `translateX(${x}%) translateY(${y}%)`;
		this.container.appendChild(ele);
	}

	clean() {
		this.container.innerHTML = "";
		this.shown = [];
	}
}
