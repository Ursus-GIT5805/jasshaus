import { ClientID } from "./wshandler";

class Option {
	name: string;
	ele: HTMLElement;
	total: number = 0;
	agrees: number = 0;

	constructor(name: string, total: number) {
		this.name = name;
		this.total = total;

		this.ele = document.createElement("div");
		this.ele.addEventListener("click", () => {
			this.agree();
			this.ele.classList.add("Selected");
		});
		this.update();
	}

	update(): void {
		this.ele.textContent = `${this.name} (${this.agrees}/${this.total})`;
	}

	setTotal(n: number): void {
		this.total = n;
		this.update();
	}

	agree(num?: number) {
		if (num !== undefined) this.agrees += num;
		else this.agrees += 1;
		this.update();
	}
}

class VoteManager {
	total: number = 0;
	options: Option[] = [];
	ele: HTMLElement;
	votes = new Map<number, number>();

	constructor(
		text: string,
		total: number,
		options: string[],
		container: HTMLElement,
		voteCallback?: (index: number) => void,
	) {
		this.total = total;
		let ele = document.createElement("div");
		ele.className = "VoteButtons";

		for (let i = 0; i < options.length; ++i) {
			let opt = new Option(options[i], total);
			if (voteCallback) opt.ele.addEventListener("click", () => voteCallback(i));

			this.options.push(opt);
			ele.appendChild(opt.ele);
		}

		let cont = document.createElement("div");
		cont.className = "VoteWindow";
		let h2 = document.createElement("h2");
		h2.textContent = text;
		cont.appendChild(h2);
		cont.appendChild(ele);
		this.ele = cont;

		container.appendChild(cont);
	}

	agreeTo(opt: number, useVote: boolean, client_id?: number): void {
		if (useVote) {
			this.options[opt].ele.click();
		} else {
			this.options[opt].agree();
		}

		if (client_id !== undefined) this.votes.set(client_id, opt);
	}

	setTotal(total: number): void {
		this.total = total;
		for (let opt of this.options) opt.setTotal(total);
	}

	onClientQuit(client_id: number): void {
		let vote = this.votes.get(client_id);
		this.votes.delete(client_id);

		if (vote !== undefined) this.options[vote].agree(-1);
		this.setTotal(this.total - 1);
	}

	remove() {
		this.ele.remove();
	}
}

export class VoteHandler {
	/// Only counts the players, since spectators can't vote
	num_clients: number = 1;
	is_spectating: boolean = false;
	container: HTMLElement;

	vote?: VoteManager = undefined;
	callback?: (index: number) => void = undefined;

	constructor(container?: HTMLElement, callback?: (index: number) => void) {
		if (container) this.container = container;
		else this.container = document.body;

		this.callback = callback;
	}

	/// Only display the votes of the others
	spectate() {
		this.is_spectating = true;
		this.num_clients = 0;
	}

	onclient() {
		this.num_clients += 1;
		if (this.vote) this.vote.setTotal(this.num_clients);
	}

	onclientleave(client_id: ClientID) {
		this.num_clients -= 1;
		if (this.vote) this.vote.onClientQuit(client_id);
	}

	onvote(vote: number, client_id: ClientID) {
		if (!this.vote) return;
		this.vote.agreeTo(vote, false, client_id);
	}

	onnewvote(type: string) {
		let opts: string[] = [];

		if (type == "Revanche") opts = ["Ja", "Nein"];

		this.vote = new VoteManager(type, this.num_clients, opts, document.body, this.callback);
		if (this.is_spectating) this.vote.ele.style.pointerEvents = "none";
	}

	onvotequit() {
		if (this.vote) this.vote.remove();
		this.vote = undefined;
	}
}
