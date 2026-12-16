const gridColumns = {
  id: "ID",
  title: "Название",
  parent: "Родитель",
  slug: "Псевдоним",
  template: "Шаблон",
  published: "Публикация",
  menu: "Меню",
  model: "Модель",
  lang: "Язык",
  domain: "Домен",
  start: "Начало (Unix)",
  end: "Конец (Unix)",
};
function gridValue(p, k) {
  if (k.startsWith("tv:")) {
    const name = k.slice(3);
    return Object.hasOwn(p.fields || {}, name) ? p.fields[name] : "—";
  }
  const value = p[k];
  return typeof value === "boolean"
    ? value
      ? "Да"
      : "Нет"
    : String(value ?? "");
}
function gridRows(pages, q) {
  const term = q.trim().toLowerCase();
  return pages.filter(
    (p) =>
      !p.deleted &&
      !p.restricted &&
      [p.id, p.slug, p.title].join(" ").toLowerCase().includes(term),
  );
}
// next
