const $ = (s) => document.querySelector(s);
let version,
  offset = 0,
  serial = 0,
  filter = {};
async function api(url, data) {
  const r = await fetch(
    "/admin/v1/" + url,
    data === undefined
      ? {}
      : {
          method: "POST",
          headers: {
            "X-CSRF-TOKEN": token,
            "Content-Type": "application/json",
          },
          body: JSON.stringify(data),
        },
  );
  if (!r.ok)
    throw Error(
      r.status === 409
        ? "Версия изменилась. Обновите список."
        : (await r.text()).slice(0, 200) || "Ошибка " + r.status,
    );
  return r.json();
}
function message(e) {
  $("#status").textContent = e.message;
}
function criteria() {
  const flag = (id) => ($(id).value === "" ? undefined : $(id).value === "1");
  return {
    q: $("#q").value,
    body: $("#body").checked,
    tv: $("#tv").value,
    value: $("#value").value,
    sort: [$("#sort1").value, $("#sort2").value].filter(Boolean),
    parent: $("#parent").valueAsNumber,
    template: $("#template").value,
    published: flag("#published"),
    menu: flag("#menu"),
  };
}
async function load(start = 0) {
  const seq = ++serial;
  try {
    const result = await api("table", {
      version,
      offset: start,
      limit: 25,
      filter,
    });
    if (seq !== serial) return;
    version = result.version;
    offset = start;
    $("#rows").replaceChildren();
    for (const p of result.pages) {
      const row = $("#rows").insertRow();
      row.insertCell().textContent = p.id;
      const a = document.createElement("a");
      a.href = "/admin?workspace#" + p.id;
      a.textContent = p.title;
      row.insertCell().append(a);
      for (const value of [p.slug, p.template, p.published ? "Да" : "Нет"])
        row.insertCell().textContent = value;
    }
    $("#prev").disabled = !offset;
    $("#next").disabled = offset + 25 >= result.total;
    $("#status").textContent =
      "Найдено: " +
      result.total +
      " · " +
      (result.pages.length ? start + 1 : 0) +
      "–" +
      (start + result.pages.length) +
      " · v" +
      version;
  } catch (e) {
    if (seq === serial) message(e);
  }
}
$("#prev").onclick = () => load(offset - 25);
$("#next").onclick = () => load(offset + 25);
$("#reload").onclick = () => {
  version = undefined;
  load();
};
$("#filters").onsubmit = (e) => {
  e.preventDefault();
  filter = criteria();
  load();
};
for (const el of [$("#sort1"), $("#sort2")]) {
  el.add(new Option("Порядок дерева", ""));
  for (const [k, v] of Object.entries({
    id: "ID",
    title: "Название",
    slug: "Адрес",
    template: "Шаблон",
    parent: "Родитель",
    published: "Публикация",
  })) {
    el.add(new Option(v + " ↑", k));
    el.add(new Option(v + " ↓", "-" + k));
  }
}
// next
load();
