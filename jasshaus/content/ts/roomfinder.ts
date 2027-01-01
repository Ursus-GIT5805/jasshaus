export function construct_fetch_url(port: number) {
	let local = window.location.protocol == "file:" || window.location.protocol == "http:";

	if (local) return `http://${location.hostname}:${port}/rooms`;
	return `${location.origin}/rooms`;
}

/// Spectators never get a seat, even if there's a free one
export function enter_room(id: number | string, spectate: boolean = false) {
	const suffix = spectate ? "&spectate=1" : "";
	window.location.assign(`game.html?room=${id}${suffix}`);
}

export async function request_room(url: string, data: any): Promise<Response> {
	let response = await fetch(url, {
		method: "POST",
		body: JSON.stringify(data),
	});

	return response;
}

export async function get_rooms(url: string) {
	let response = await fetch(url, {
		method: "GET",
	});

	return await response.json();
}
