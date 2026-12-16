const assert = require("node:assert/strict"),
  fs = require("node:fs");
const grid = fs.readFileSync("resources/js/manager/grid-data.js", "utf8");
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
// next
console.log("Resource table OK");
