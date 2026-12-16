// Generate only for new pages created with Add. Manual edits always win.
const slugDrafts = new WeakSet();
function proposedSlug(title, page, pages) {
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
  const base =
    text
      .replace(/[^a-z0-9]+/g, "-")
      .slice(0, 72)
      .replace(/^-+|-+$/g, "") || "page-" + page.id;
  const taken = new Set(["admin", "account", "media", "files"]);
  for (const p of pages)
    if (p.parent === page.parent && p.id !== page.id) taken.add(p.slug);
  let result = base;
  for (let i = 2; taken.has(result); i++) result = base + "-" + i;
  return result;
}
function updateNewSlug(page, key) {
  if (key === "slug") slugDrafts.delete(page);
  if (
    (key === "title" || key === "parent") &&
    slugDrafts.has(page) &&
    !baseline.pages.some((p) => p.id === page.id) &&
    !formFor(page)?.hidden?.includes("slug")
  ) {
    page.slug = proposedSlug(page.title, page, site.pages);
    $("#slug").value = page.slug;
  }
}
