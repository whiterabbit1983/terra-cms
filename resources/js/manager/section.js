async function renderSection(name, reload) {
  list.replaceChildren();
  const head = row(name),
    query = document.createElement("input"),
    view = document.createElement("div");
  query.maxLength = 256;
  query.placeholder = "@@extension_request@@";
  head.append(query);
  list.append(view);
  const controls = document.createElement("form");
  head.after(controls);
  controls.onsubmit = guarded(async (e) => {
    e.preventDefault();
    await render();
  });
  let ready = false,
    token;
  async function render(write = false) {
    const values = ready
      ? Object.fromEntries(
          [...controls.querySelectorAll("input,select")]
            .filter((c) => c.name)
            .map((c) => [
              c.name,
              c.type === "checkbox" ? (c.checked ? "1" : "0") : c.value,
            ]),
        )
      : undefined;
    const data = await action("section", {
      name,
      query: query.value,
      values,
      commit: write === true ? token : undefined,
    });
    token = data.token;
    if (!ready) {
      if (token)
        button(head, "@@save_data@@", () => render(true)).id = "saveSection";
      for (const [key, f] of Object.entries(data.form)) {
        const label = document.createElement("label"),
          control = document.createElement(
            f.kind === "select" ? "select" : "input",
          );
        if (f.kind === "select") {
          control.add(new Option("—", ""));
          for (const value of f.options) control.add(new Option(value, value));
        } else {
          control.type = f.kind;
          if (f.kind === "number") control.step = "any";
        }
        control.name = key;
        control.required = f.required;
        label.append(f.label + (f.required ? " * " : " "), control);
        controls.append(label);
      }
      ready = true;
    }
    const title = document.createElement("h3"),
      table = document.createElement("table");
    title.textContent = data.title;
    view.replaceChildren(title, table);
    const header = table.createTHead().insertRow();
    for (const label of data.columns) {
      const cell = document.createElement("th");
      cell.textContent = label;
      header.append(cell);
    }
    for (const values of data.rows) {
      const line = table.insertRow();
      for (const value of values) line.insertCell().textContent = value;
    }
  }
  button(head, "@@refresh@@", render);
  button(head, "@@back@@", reload);
  return render();
}
