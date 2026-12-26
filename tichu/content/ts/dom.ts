/// Create an element with the given classes and text
export function createEle<K extends keyof HTMLElementTagNameMap>(
	tag: K,
	class_name = "",
	text = "",
): HTMLElementTagNameMap[K] {
	let ele = document.createElement(tag);
	ele.className = class_name;
	ele.textContent = text;
	return ele;
}

export function setVisible(ele: HTMLElement, visible: boolean) {
	ele.style.display = visible ? "block" : "none";
}

/// Set the text of all elements with the attribute text="name"
export function setTextOf(name: string, text: string) {
	document.querySelectorAll(`*[text="${name}"]`).forEach((ele) => {
		ele.textContent = text;
	});
}
