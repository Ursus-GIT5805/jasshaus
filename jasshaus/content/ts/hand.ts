export const DATA: string = "cardinfo";

const cardDataMap = new WeakMap<HTMLElement, any>();

export class Hand<Card extends object> {
	container: HTMLElement;
	cards_gen: number = 0;
	content_handler: (ele: Card) => HTMLElement;
	play_handler: (ele: Card) => void;
	selection_handler: undefined | ((ele: Card[]) => void);

	selecting: boolean = false;
	/// If the mouse was pressed outside of the hand. Pressing on a card drags it instead.
	sweeping: boolean = false;
	allow_reshuffling: boolean = false;

	allow_clicks: boolean = true;
	indicate_new: boolean = true;

	constructor(
		container: HTMLElement,
		content_handler: (ele: Card) => HTMLElement,
		play_handler: (ele: Card) => void,
	) {
		this.container = container;
		this.content_handler = content_handler;
		this.play_handler = play_handler;

		// ---

		document.addEventListener("mousedown", (e) => {
			this.sweeping = !this.container.contains(e.target as Node);
		});

		this.container.addEventListener("dragenter", (e) => {
			e.preventDefault();
			this.container.classList.add("DragOver");
		});
		this.container.ondragleave = (e: MouseEvent) => {
			let rt = e.relatedTarget as HTMLElement;
			if (!this.container.contains(rt)) this.clearDragMarks();
		};

		this.container.addEventListener("dragover", (e) => e.preventDefault());
		this.container.addEventListener("drop", () => this.clearDragMarks());

		// The browser can skip "dragleave" if the mouse moves fast
		document.addEventListener("dragover", (e) => {
			if (!this.container.contains(e.target as Node)) this.clearDragMarks();
		});
		document.addEventListener("dragend", () => this.clearDragMarks());
	}

	/// Remove the gap where the dragged card would be inserted
	private clearInsertMarks() {
		for (const child of Array.from(this.container.children)) {
			child.classList.remove("InsertLeft", "InsertRight");
		}
	}

	/// Remove everything that's only shown while dragging over the hand
	private clearDragMarks() {
		this.container.classList.remove("DragOver");
		this.clearInsertMarks();
	}

	private toggleSelected(ele: HTMLElement) {
		ele.classList.toggle("Selected");
		this.selection_handler?.(this.get_selected());
	}

	/// Get all cards in the current hand
	getCards(): Card[] {
		let iter = Array.from(this.container.children).map(
			(child) => cardDataMap.get(child as HTMLElement) as Card,
		);

		return iter;
	}

	/// Append a new card
	appendCard(card: Card) {
		const id = `card${this.cards_gen}`;
		this.cards_gen += 1;

		let ele = this.content_handler(card);

		cardDataMap.set(ele, card);
		ele.setAttribute("id", id);
		ele.setAttribute("draggable", "true");

		ele.addEventListener("click", () => {
			if (this.selecting) {
				this.toggleSelected(ele);
				return;
			}

			// The card is removed by update(), as soon as the server confirms it
			const is_legal = !ele.classList.contains("Illegal");
			if (is_legal && this.allow_clicks) this.play_handler(card);
		});

		ele.onmouseenter = (e) => {
			if (!this.selecting || !this.sweeping) return;

			// If left button is down
			if (e.buttons == 1) this.toggleSelected(ele);
		};

		const card_string = JSON.stringify(card);
		ele.ondragstart = (e) => {
			let can_drag = !ele.classList.contains("Illegal");
			if (!can_drag) {
				e.preventDefault();
				return;
			}

			e.dataTransfer?.setData("card", card_string);

			const parent_id = ele.parentElement?.getAttribute("id");
			if (parent_id) e.dataTransfer?.setData("parent", parent_id);
			e.dataTransfer?.setData("id", id);

			if (e.dataTransfer) {
				let node = ele;

				e.dataTransfer.effectAllowed = "move";
				e.dataTransfer.setDragImage(node, e.offsetX, e.offsetY);
			}
		};

		ele.ondragover = (e) => {
			if (!this.allow_reshuffling) return;
			e.preventDefault();

			let box = ele.getBoundingClientRect();
			let on_left = e.clientX < box.left + box.width / 2;

			this.clearInsertMarks();
			let cls = on_left ? "InsertLeft" : "InsertRight";
			ele.classList.add(cls);
		};

		ele.ondrop = (e) => {
			if (!this.allow_reshuffling) return;

			// Insert it where the gap is shown
			let on_left = ele.classList.contains("InsertLeft");

			let id = e.dataTransfer?.getData("id");
			let card = e.dataTransfer?.getData("card");

			if (id === undefined || card === undefined) return;

			let dragged = document.getElementById(id);
			if (!dragged) return;

			if (on_left) ele.parentNode?.insertBefore(dragged, ele);
			else ele.parentNode?.insertBefore(dragged, ele.nextSibling);
		};

		if (this.indicate_new) {
			ele.classList.add("NewCard");
			let mouseLeaveHandler = () => {
				ele.classList.remove("NewCard");
				ele.removeEventListener("mouseleave", mouseLeaveHandler);
			};
			ele.addEventListener("mouseleave", mouseLeaveHandler);
		}

		this.container.appendChild(ele);
	}

	/// Sort the card according to the given function
	sort(fn: (card: Card) => number) {
		let arr: [number, HTMLElement][] = [];
		Array.from(this.container.children).forEach((child) => {
			let htmlChild = child as HTMLElement;
			let card = cardDataMap.get(htmlChild) as Card;
			let num = fn(card);
			htmlChild.remove();
			arr.push([num, htmlChild]);
		});

		arr.sort((a, b) => a[0] - b[0]);

		for (let data of arr) {
			let [_, ele] = data;
			this.container.appendChild(ele);
		}
	}

	/// Erase all cards matching the given card
	erase(card: Card) {
		let card_string = JSON.stringify(card);

		Array.from(this.container.children)
			.filter((child) => {
				let cc = cardDataMap.get(child as HTMLElement) as Card;
				return JSON.stringify(cc) == card_string;
			})
			.forEach((child) => {
				child.remove();
			});
	}

	/// Clear the hand
	clear() {
		this.container.innerHTML = "";
	}

	/// Set the cards according to list
	setCards(cards: Card[]) {
		this.clear();
		for (let card of cards) this.appendCard(card);
	}

	/// Only change what's different, so dragging and selecting isn't interrupted
	update(cards: Card[]) {
		const old_cards = this.getCards();
		const old_keys = new Set(old_cards.map((card) => JSON.stringify(card)));
		const new_keys = new Set(cards.map((card) => JSON.stringify(card)));

		const has_new_cards = cards.some((card) => !old_keys.has(JSON.stringify(card)));
		if (has_new_cards) {
			this.setCards(cards);
			return;
		}

		for (const card of old_cards) {
			if (!new_keys.has(JSON.stringify(card))) this.erase(card);
		}
	}

	/// Determine for each card if it's legal
	setLegality(handler: (card: Card) => boolean) {
		Array.from(this.container.children).forEach((child) => {
			let htmlChild = child as HTMLElement;
			let cc = cardDataMap.get(htmlChild) as Card;
			if (handler(cc)) htmlChild.classList.remove("Illegal");
			else htmlChild.classList.add("Illegal");
		});
	}

	/// Determine for each card if it should appear selected
	setSelected(handler: (card: Card) => boolean) {
		for (let child of this.container.children) {
			let htmlChild = child as HTMLElement;
			let cc = cardDataMap.get(htmlChild) as Card;
			if (handler(cc)) htmlChild.classList.add("Selected");
			else htmlChild.classList.remove("Selected");
		}
	}

	/// Determine for each card if it should be hidden. It keeps its place in the hand.
	setHidden(handler: (card: Card) => boolean) {
		for (let child of this.container.children) {
			let card = cardDataMap.get(child as HTMLElement) as Card;
			child.classList.toggle("Hidden", handler(card));
		}
	}

	/// Toggle select mode. If a boolean is provided, set the mode instead.
	selectMode(select?: boolean): boolean {
		if (select !== undefined) this.selecting = select;
		else this.selecting = !this.selecting;
		this.setSelected(() => false);

		if (this.selection_handler) this.selection_handler([]);

		return this.selecting;
	}

	/// Return the currently selected cards
	get_selected(): Card[] {
		let iter = Array.from(this.container.children)
			.filter((child) => child.classList.contains("Selected"))
			.map((child) => {
				let cc = cardDataMap.get(child as HTMLElement) as Card;
				return cc;
			});

		return iter;
	}
}
