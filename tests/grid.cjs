const assert = require("node:assert/strict"),
  fs = require("node:fs");
const messages = require("../resources/ru.json");
const grid = fs.readFileSync("resources/js/manager/grid-data.js", "utf8")
  .replace(/@@(\w+)@@/g, (_, key) => messages[key]);
const { gridRows, gridValue } = new Function(
  grid + ";return {gridRows,gridValue}",
)();
const pages = [
  { id: 2, title: "Лес", slug: "forest", published: false },
  { id: 3, title: "Горы" },
  { id: 4, deleted: true },
  { id: 5, restricted: true },
];
assert.equal(gridRows(pages, "").length, 2);
assert.equal(gridRows(pages, "ЛЕС")[0].id, 2);
assert.equal(gridValue(pages[0], "published"), "Нет");
assert.equal(gridValue({ fields: { cost: "0" } }, "tv:cost"), "0");
assert.equal(gridValue({ fields: { cost: "" } }, "tv:cost"), "");
assert.equal(gridValue({ fields: {} }, "tv:constructor"), "—");
const gridOrder = new Function(grid + ";return gridOrder")();
const prices = [10, -3, 10, 2].map((cost, id) => ({
  id,
  fields: { cost: String(cost) },
  title: id === 1 ? "skip" : "x",
}));
const rules = [
  { key: "tv:cost", sort: "asc" },
  { key: "id", sort: "desc" },
];
assert.deepEqual(
  gridOrder([...prices], rules, { cost: { kind: "number" } }).map((p) => p.id),
  [1, 3, 2, 0],
);
assert.deepEqual(
  gridOrder(
    prices,
    [
      { key: "title", term: "X" },
      { key: "tv:cost", term: "10", mode: "eq" },
    ],
    {},
  ).map((p) => p.id),
  [0, 2],
);
const gridDecode = new Function(grid + ";return gridDecode")();
assert.deepEqual(
  gridDecode(
    encodeURIComponent(
      JSON.stringify({ rules, query: "дом", visible: ["tv:gone", "slug"] }),
    ),
    { slug: "Адрес" },
  ).visible,
  ["id", "title", "slug"],
);
const similar = new Function(grid + ";return gridSimilar")();
const docs = [
  "Берег реки под сосной",
  "БЕРЕГ  реки под сосной",
  "Берег реки под дубом",
  "  ",
  "совсем иное",
].map((content, id) => ({ content, id }));
assert.equal(similar(docs).length, 1);
assert.deepEqual(
  similar(docs, docs[0]).map((x) => x[2]),
  [1, 0.6],
);
assert.throws(() => similar(docs, { resource: { type: "static" } }));
const csv = new Function(grid + ";return gridCSV")();
assert.equal(
  csv([{ title: '=A1,"X"\ny', fields: { cost: "-2" } }], ["title", "tv:cost"]),
  `"'title","'tv:cost"\r\n"'=A1,""X""\ny","'-2"\r\n`,
);
assert.throws(() => csv(Array(10001), ["id"]));
console.log("Resource table OK");
