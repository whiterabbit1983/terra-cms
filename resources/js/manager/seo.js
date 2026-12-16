// Generate only for new pages created with Add. Manual edits always win.
const slugDrafts = new WeakSet();
function slugControls() {
  const rules = site.slug_rules || {
    enabled: true,
    separator: "-",
    length: 72,
    append_id: false,
  };
  const r = row("Новые страницы · адрес по заголовку");
  r.insertAdjacentHTML(
    "beforeend",
    '<label><input id="autoSlug" type="checkbox"> Включить</label><select aria-label="Разделитель" id="slugSeparator"><option>-</option><option>_</option></select><label>Основа<input id="slugLength" type="number" min="12" max="96"></label><label><input type="checkbox" id="slugId"> Добавить ID</label>',
  );
  r.insertAdjacentHTML(
    "beforeend",
    '<label><input id="rememberUrls" type="checkbox"> 301 для прежних адресов основного сайта</label>',
  );
  $("#rememberUrls").checked = !!rules.remember;
  $("#autoSlug").checked = rules.enabled;
  $("#slugSeparator").value = rules.separator;
  $("#slugLength").value = rules.length;
  $("#slugId").checked = rules.append_id;
  button(r, "Применить правила URL", () => {
    site.slug_rules = {
      remember: $("#rememberUrls").checked,
      enabled: $("#autoSlug").checked,
      separator: $("#slugSeparator").value,
      length: Number($("#slugLength").value),
      append_id: $("#slugId").checked,
    };
    changed();
    statusText("Правила изменены. Сохраните всё.");
  });
}
function proposedSlug(
  title,
  page,
  pages,
  { separator = "-", length = 72, append_id = false } = {},
) {
  const letters = "абвгдеёжзийклмнопрстуфхцчшщъыьэюяіїєґ";
  const latin =
    "a b v g d e yo zh z i y k l m n o p r s t u f kh ts ch sh shch - y - e yu ya i yi ye g".split(
      " ",
    );
  const text = Array.from(
    title.slice(0, 512).normalize("NFC").toLowerCase(),
    (c) => {
      const i = letters.indexOf(c);
      return i < 0 ? c : latin[i] === "-" ? "" : latin[i];
    },
  )
    .join("")
    .normalize("NFD")
    .replace(/[\u0300-\u036f]/g, "");
  const stem = text
    .replace(/[^a-z0-9]+/g, "-")
    .slice(0, length)
    .replace(/^-+|-+$/g, "")
    .replaceAll("-", separator);
  const base =
    (stem || "page") + (!stem || append_id ? separator + page.id : "");
  const taken = new Set(["admin", "account", "media", "files"]);
  for (const p of pages)
    if (p.parent === page.parent && p.id !== page.id) taken.add(p.slug);
  let result = base;
  for (let i = 2; taken.has(result); i++) result = base + separator + i;
  return result;
}
function updateNewSlug(page, key) {
  if (key === "slug") slugDrafts.delete(page);
  if (
    (key === "title" || key === "parent") &&
    site.slug_rules?.enabled !== false &&
    slugDrafts.has(page) &&
    !baseline.pages.some((p) => p.id === page.id) &&
    !formFor(page)?.hidden?.includes("slug")
  ) {
    page.slug = proposedSlug(page.title, page, site.pages, site.slug_rules);
    $("#slug").value = page.slug;
  }
}
