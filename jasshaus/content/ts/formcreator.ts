interface Form {
	ele?: HTMLElement;
	get: () => any;
	set: (val: any) => void;
}

const NULL_FORM: Form = {
	ele: undefined,
	get: () => undefined,
	set: () => {},
};

const PROPERTY_PREFIX = "#";

const PROP_NAME = "#name";
const PROP_DESC = "#desc";
const PROP_TYPE = "#type";
const PROP_DEFAULT = "#default";
const PROP_ONCHANGE = "#onchange";

// Dictionary containing the handler of Type-Form
var form_type_handler: { [key: string]: () => Form } = {
	int: createInt,
	string: createString,
	bool: createCheckbox,
	none: () => NULL_FORM,
};

function createCheckbox(): Form {
	let input = document.createElement("input");
	input.type = "checkbox";
	return {
		ele: input,
		get: () => input.checked,
		set: (val) => {
			input.checked = val;
		},
	};
}

function createString(): Form {
	let input = document.createElement("input");
	input.type = "text";
	return {
		ele: input,
		get: () => input.value,
		set: (val) => {
			input.value = val;
		},
	};
}

function createInt(): Form {
	let input = document.createElement("input");
	input.type = "number";
	return {
		ele: input,
		get: () => Number(input.value),
		set: (val) => {
			input.value = val;
		},
	};
}

// ===== Object/List handler =====

/// Create a form from a string
function create_primitive_form(str: string, ident?: string, desc?: string): Form {
	if (!(str in form_type_handler)) throw new Error(`Form type '${str}' does not exist!`);

	let div = document.createElement("div");
	div.classList.add("Form", "PrimitiveForm");
	let inp = document.createElement("div");

	if (ident) {
		let label = document.createElement("label");
		label.textContent = `${ident}: `;
		inp.appendChild(label);
	}

	// Create form
	let form = form_type_handler[str]();

	if (form.ele) {
		inp.appendChild(form.ele);
		form.ele = div;
	}

	div.appendChild(inp);
	if (desc) {
		let descDiv = document.createElement("div");
		let italic = document.createElement("i");
		italic.textContent = `(${desc})`;
		descDiv.appendChild(italic);
		div.appendChild(descDiv);
	}

	return form;
}

// ===== All this code, for these exports =====

export function extractDefault(entry: any): any {
	if (entry.hasOwnProperty("#default")) return entry["#default"];

	if (Object.prototype.toString.call(entry) === "[object Object]") {
		let out: any = {};
		for (let key in entry) {
			if (key.startsWith("#")) continue;
			out[key] = extractDefault(entry[key]);
		}

		return out;
	}

	return undefined;
}

function create_basic_form(form: any, ident?: string): Form {
	let ele = document.createElement("div");
	ele.classList.add("Form");
	let children: { [id: string]: Form } = {};

	let name = form[PROP_NAME] || ident;
	if (name) {
		let h3 = document.createElement("h3");
		h3.textContent = name;
		ele.appendChild(h3);
	}

	let desc = form[PROP_DESC];
	if (desc) {
		let italic = document.createElement("i");
		italic.textContent = `(${desc})`;
		ele.appendChild(italic);
	}

	if (form.hasOwnProperty(PROP_TYPE)) {
		let is_primitive_form = typeof form[PROP_TYPE] === "string";

		if (is_primitive_form) {
			return create_primitive_form(form[PROP_TYPE], name, desc);
		} else {
			return createForm(form[PROP_TYPE], name);
		}
	}

	for (const key in form) {
		if (key.startsWith(PROPERTY_PREFIX)) continue;

		let child_form = createForm(form[key], key);
		if (child_form.ele) ele.appendChild(child_form.ele);

		children[key] = child_form;
	}

	let get = () => {
		let out: any = {};
		for (const key in children) out[key] = children[key].get();
		return out;
	};

	let set = (val: any) => {
		for (const key in val) {
			if (!children.hasOwnProperty(key)) {
				throw new Error(`Invalid property name on form set: ${key}`);
			}
			children[key].set(val[key]);
		}
	};

	return { ele, get, set };
}

function create_option_form(form: any, ident?: string): Form {
	let ele = document.createElement("div");
	ele.classList.add("Form", "OptionForm");
	let children: { [id: string]: Form } = {};

	let title = form[PROP_NAME] || ident;
	if (title) {
		let h3 = document.createElement("h3");
		h3.textContent = title;
		ele.appendChild(h3);
	}

	let desc = form[PROP_DESC];
	if (desc) {
		let italic = document.createElement("i");
		italic.textContent = `(${desc})`;
		ele.appendChild(italic);
	}

	let onchange = form[PROP_ONCHANGE];

	// Create a select element for the option form
	let select = document.createElement("select");
	select.addEventListener("change", () => {
		let key = select.value;
		if (typeof key !== "string") return undefined;

		for (const k in children) {
			if (children[k].ele) children[k].ele!.style.display = "none";
		}
		if (children[key] && children[key].ele) {
			children[key].ele!.style.display = "block";
		}
	});

	ele.appendChild(select);

	let first = true;

	for (const key in form) {
		if (key.startsWith(PROPERTY_PREFIX)) continue;

		let child_form = createForm(form[key], key);
		if (child_form.ele) {
			if (!first) child_form.ele.style.display = "none";
			ele.appendChild(child_form.ele);
		}

		children[key] = child_form;

		let opt_name = form[key][PROP_NAME] || key;
		let option = document.createElement("option");
		option.textContent = opt_name;
		option.value = key;
		select.appendChild(option);

		first = false;
	}

	let get = () => {
		let key = select.value;
		if (typeof key !== "string") return undefined;

		let val = children[key].get();

		if (val === undefined) return key;

		let out: any = {};
		out[key] = val;
		return out;
	};

	let set = (val: any) => {
		if (typeof val === "string") {
			select.value = val;
		} else {
			let key = Object.keys(val)[0];
			children[key].set(val[key]);
		}

		onchange?.(val);
	};

	if (onchange !== undefined) {
		select.addEventListener("change", () => onchange(get()));
	}

	return { ele, get, set };
}

function create_list_form(form: any, ident?: string): Form {
	if (!form.hasOwnProperty(PROP_TYPE)) throw new Error("List Forms must provide a #type property!");

	let ele = document.createElement("div");
	ele.classList.add("Form", "ListForm");

	let title = form[PROP_NAME] || ident;
	if (title) {
		let h3 = document.createElement("h3");
		h3.textContent = title;
		ele.appendChild(h3);
	}

	let desc = form[PROP_DESC];
	if (desc) {
		let italic = document.createElement("i");
		italic.textContent = `(${desc})`;
		ele.appendChild(italic);
	}

	let list = document.createElement("div");
	ele.appendChild(list);

	let size = -1;
	if (form.hasOwnProperty("#size")) size = form["#size"];

	let name_handler = (_: any) => undefined;
	if (form.hasOwnProperty("#name_handler")) name_handler = form["#name_handler"];

	let resizable = (false || form["#resizable"]) && size == -1;
	let moveable = false || form["#moveable"];

	let children: Form[] = [];

	let append_new = (def?: any) => {
		let entryEle = document.createElement("div");
		entryEle.classList.add("ListFormEntry");

		let nth = children.length;
		let child = createForm(form["#type"], name_handler(nth));

		let buttons = document.createElement("div");
		buttons.classList.add("ListFormButtons");

		if (moveable) {
			let up = document.createElement("button");
			up.textContent = "Up";
			up.addEventListener("click", () => {
				let idx = Array.from(entryEle.parentNode?.children || []).indexOf(entryEle);
				if (idx == 0) return;
				let prev = entryEle.previousElementSibling;
				if (prev) {
					entryEle.parentNode?.insertBefore(entryEle, prev);
					[children[idx - 1], children[idx]] = [children[idx], children[idx - 1]];
				}
			});
			buttons.appendChild(up);
		}

		if (resizable) {
			let del = document.createElement("button");
			del.textContent = "Remove";
			del.addEventListener("click", () => {
				let idx = Array.from(entryEle.parentNode?.children || []).indexOf(entryEle);
				entryEle.remove();
				children.splice(idx, 1);
			});

			buttons.appendChild(del);
		}

		if (moveable) {
			let down = document.createElement("button");
			down.textContent = "Down";
			down.addEventListener("click", () => {
				let idx = Array.from(entryEle.parentNode?.children || []).indexOf(entryEle);
				if (children.length <= idx + 1) return;
				let next = entryEle.nextElementSibling;
				if (next) {
					entryEle.parentNode?.insertBefore(next, entryEle);
					[children[idx + 1], children[idx]] = [children[idx], children[idx + 1]];
				}
			});
			buttons.appendChild(down);
		}

		entryEle.appendChild(buttons);

		if (child.ele) entryEle.appendChild(child.ele);
		if (def !== undefined) child.set(def);

		list.appendChild(entryEle);
		children.push(child);
	};

	if (size != -1) {
		for (let i = 0; i < size; ++i) append_new();
	}

	if (resizable) {
		let create = document.createElement("button");
		create.textContent = "Add";
		create.addEventListener("click", () => append_new());

		ele.appendChild(create);
	}

	let get = () => Array.from(children.map((child) => child.get()));
	let set = (val: any[]) => {
		list.innerHTML = "";
		children = [];

		for (let c of val) append_new(c);
	};

	return { ele, get, set };
}

export function add_custom_type(name: string, handler: () => Form) {
	form_type_handler[name] = handler;
}

export function createForm(form: any, ident?: string, def?: any): Form {
	let is_option = false || form["#option"];
	let is_list = false || form["#list"];
	let is_type = typeof form === "string";

	if (is_option && is_list)
		throw new Error("Form can't be a list and option form at the same time!");

	let data;
	if (is_option) data = create_option_form(form, ident);
	else if (is_list) data = create_list_form(form, ident);
	else if (is_type) data = create_primitive_form(form, ident);
	else data = create_basic_form(form, ident);

	if (form.hasOwnProperty(PROP_DEFAULT)) data.set(form[PROP_DEFAULT]);
	if (def !== undefined) data.set(def);

	return data;
}
