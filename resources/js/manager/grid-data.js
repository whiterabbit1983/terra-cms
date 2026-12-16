const gridColumns = {
  id: "ID",
  title: "@@title_3@@",
  parent: "@@parent@@",
  slug: "@@alias@@",
  template: "@@template@@",
  published: "@@publication@@",
  menu: "@@menu@@",
  model: "@@model@@",
  lang: "@@language@@",
  domain: "@@domain@@",
  start: "@@start@@ (Unix)",
  end: "@@end@@ (Unix)",
};
function gridValue(p, k) {
  if (k.startsWith("tv:")) {
    const name = k.slice(3);
    return Object.hasOwn(p.fields || {}, name) ? p.fields[name] : "—";
  }
  const value = p[k];
  return typeof value === "boolean"
    ? value
      ? "@@yes@@"
      : "@@no@@"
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
function gridOrder(rows, rules, variables) {
  const collator = new Intl.Collator("ru", { numeric: true });
  const value = (p, k) =>
    k.startsWith("tv:") && !Object.hasOwn(p.fields || {}, k.slice(3))
      ? ""
      : gridValue(p, k);
  for (const { key, term, mode } of rules)
    if (key && term)
      rows = rows.filter((p) =>
        mode === "eq"
          ? value(p, key) === term
          : value(p, key).toLowerCase().includes(term.toLowerCase()),
      );
  const order = rules.filter((r) => r.key && r.sort);
  if (order.length)
    rows.sort((a, b) => {
      for (const { key, sort } of order) {
        const x = value(a, key),
          y = value(b, key);
        const delta =
          key.startsWith("tv:") &&
          variables[key.slice(3)]?.kind === "number" &&
          x &&
          y
            ? Number(x) - Number(y)
            : collator.compare(x, y);
        if (delta) return sort === "desc" ? -delta : delta;
      }
      return a.id - b.id;
    });
  return rows;
}
function gridDecode(encoded, columns) {
  const v = JSON.parse(decodeURIComponent(encoded));
  if (
    !Array.isArray(v.visible) ||
    !Array.isArray(v.rules) ||
    v.rules.length !== 2 ||
    typeof v.query !== "string"
  )
    throw Error("@@invalid_view@@");
  v.visible = [
    "id",
    "title",
    ...v.visible.filter((k) => Object.hasOwn(columns, k)),
  ];
  return v;
}
function gridSimilar(rows, reference) {
  const exact = new Map(),
    groups = [];
  let budget = 12000000;
  function normalized(p) {
    budget -= p.content.length;
    if (budget < 0) throw Error("@@narrow_the_selection@@: @@more_than_2@@ 12 @@million_characters@@");
    return p.content
      .normalize("NFC")
      .toLowerCase()
      .replace(/\s+/gu, " ")
      .trim();
  }
  const words = (s) =>
    new Set(s.slice(0, 16000).match(/[\p{L}\p{N}]+/gu) || []);
  const doc = (p) => (p.resource?.type || "document") === "document";
  if (reference && !doc(reference)) throw Error("@@select_document@@");
  const base = reference ? normalized(reference) : "",
    tokens = words(base);
  for (const p of rows) {
    if (!doc(p) || p === reference) continue;
    const text = normalized(p);
    if (!text) continue;
    if (!reference) {
      if (exact.has(text)) groups.push([exact.get(text), p, 1]);
      else exact.set(text, p);
      continue;
    }
    const other = words(text);
    let common = 0;
    for (const t of other) if (tokens.has(t)) common++;
    const score = common / (tokens.size + other.size - common);
    if (text === base) groups.push([reference, p, 1]);
    else if (common >= 3 && score >= 0.5)
      groups.push([reference, p, Math.min(0.999, score)]);
  }
  return groups.sort((a, b) => b[2] - a[2]).slice(0, 100);
}
function gridCSV(rows, columns) {
  if (!rows.length || rows.length > 10000 || columns.length > 64)
    throw Error("@@required_2@@ 1–10000 @@rows_and_up_to@@ 64 @@columns_3@@");
  const encoder = new TextEncoder(),
    lines = [];
  let left = 8000000;
  function line(values) {
    const data =
      values
        .map((value) => "\"'" + value.replaceAll('"', '""') + '"')
        .join(",") + "\r\n";
    left -= encoder.encode(data).length;
    if (left < 0) throw Error("@@reduce_the_selection_to@@ 8 @@mb@@");
    lines.push(data);
  }
  line(columns);
  for (const p of rows) line(columns.map((k) => gridValue(p, k)));
  return lines.join("");
}
