import { Card, get_display_cards, Trick } from "../pkg/tichu_game.js";
import { createEle } from "./dom.js";

const card_of_ele = new WeakMap<Element, Card>();

function get_card_img(card: Card): string {
	return `./img/classic/card${card.color},${card.number + 1}.jpg`;
}

export function get_card_ele(card: Card): HTMLElement {
	let ele = createEle("img", "Card");
	ele.src = get_card_img(card);
	card_of_ele.set(ele, card);
	return ele;
}

/// Get the card of an element created by `get_card_ele`
export function get_card_of_ele(ele: Element): Card | undefined {
	return card_of_ele.get(ele);
}

function cards_to_ele(cards: Card[]): HTMLElement {
	let ele = createEle("div", "Trick");
	for (let card of cards) ele.append(get_card_ele(card));
	return ele;
}

export function trick_to_ele(trick: Trick): HTMLElement {
	let cards = get_display_cards(trick);

	if (trick.kind === "Fullhouse") {
		let triplet = cards_to_ele(cards.slice(0, 3));
		let pair = cards_to_ele(cards.slice(3));

		let ele = createEle("div", "TrickWrapper");
		ele.append(triplet, pair);
		return ele;
	}

	return cards_to_ele(cards);
}

export function trick_name(trick: Trick): string {
	/// TODO especially if localising in different languages: make a Map<string,string> instead.
	return trick.kind;
}

export function number_name(num: number): string {
	const names = ["1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "Boy", "Queen", "King", "Ace"];

	return names[num];
}
