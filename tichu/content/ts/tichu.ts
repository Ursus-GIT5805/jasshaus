import { Card, get_display_cards, get_phoenix_number, Trick } from "../pkg/tichu_game.js";
import { createEle } from "./dom.js";

function get_card_img(card: Card): string {
	return `./img/classic/card${card.color},${card.number + 1}.png`;
}

/// Create the picture of a card inside a wrapper, so cards can overlap (see game.css)
export function createCardElement(card: Card): HTMLElement {
	let img = createEle("img", "Card");
	img.src = get_card_img(card);
	img.draggable = false; // The wrapper is dragged instead

	let ele = createEle("div", "CardWrapper");
	ele.append(img);

	return ele;
}

function is_phoenix(card: Card): boolean {
	return card.color === 4 && card.number === 2;
}

/// Returns what the Phoenix stands for. If it's played alone, it's half a value above the card below.
function get_phoenix_label(trick: Trick): string {
	const number = get_phoenix_number(trick);
	if (number === undefined) return "";

	const suffix = trick.kind === "Phoenix" ? " ½" : "";
	return number_name(number) + suffix;
}

function cards_to_ele(cards: Card[], phoenix_label: string): HTMLElement {
	let ele = createEle("div", "Trick");
	for (let card of cards) {
		const card_ele = createCardElement(card);
		if (is_phoenix(card)) card_ele.append(createEle("div", "CardLabel", phoenix_label));
		ele.append(card_ele);
	}
	return ele;
}

export function trick_to_ele(trick: Trick): HTMLElement {
	let cards = get_display_cards(trick);
	const phoenix_label = get_phoenix_label(trick);

	if (trick.kind === "Fullhouse") {
		let triplet = cards_to_ele(cards.slice(0, 3), phoenix_label);
		let pair = cards_to_ele(cards.slice(3), phoenix_label);

		let ele = createEle("div", "TrickWrapper");
		ele.append(triplet, pair);
		return ele;
	}

	return cards_to_ele(cards, phoenix_label);
}

export function trick_name(trick: Trick): string {
	/// TODO especially if localising in different languages: make a Map<string,string> instead.
	return trick.kind;
}

export function number_name(num: number): string {
	const names = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "Jack", "Queen", "King", "Ace"];

	return names[num];
}
