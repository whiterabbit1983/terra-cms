const assert = require("node:assert/strict");
const vm = require("node:vm");
const ctx = vm.createContext({ TextEncoder });
vm.runInContext(
  require("node:fs").readFileSync("resources/js/manager/content.js", "utf8"),
  ctx,
);
const pages = [
    { id: 1, title: "=1+2", content: 'Тест, "text"\r\nследующая строка' },
    { id: 2, title: "Second", content: "" },
  ],
  site = { version: 7, pages };
const source = ctx.csvExport(7, pages);
assert(source.includes('"\'=1+2"'));
assert.equal(ctx.csvChanges(source, site).length, 0);
const edits = ctx.csvChanges(source.replace("Second", "Новое"), site);
assert.equal(edits[0].title, "Новое");
assert.equal(pages[1].title, "Second");
for (const invalid of [
  source.replace("7,2", "7,1"),
  source.replace("7,2", "7,3"),
  source.replace("7,1", "6,1"),
  source.slice(0, -3),
  source.replace("'=1", "=1"),
  source + "bad",
])
  assert.throws(() => ctx.csvChanges(invalid, site));
const fixture = {
  pages: [
    { id: 1, template: "Base", fields: { photos: '[{"src":"/media/12"}]' } },
  ],
  templates: { Base: "[[$A]]", Old: "[[$Z]]" },
  chunks: { A: "[[Resources? &tpl=\x60B\x60]]", B: "ok", Z: "[[$Z]]" },
};
const report = ctx.inventory(fixture, [{ id: 1 }, { id: 12 }]);
assert.deepEqual([...report.unused], ["templates:Old", "chunks:Z", "media:1"]);
assert(report.reachable.has("chunks:B"));
console.log("Unused candidates OK");
const upstream = ctx.impact(report.graph, "chunks:B", true);
assert.equal(upstream.depth.get("pages:1"), 3);
assert.equal(ctx.impact(report.graph, "chunks:Z").cycle, true);
const extra = ctx.inventory(
  {
    ...fixture,
    templates: { Base: "[[++hello]][[~2]][[@Stamp]][[Hello]]" },
    snippets: { Hello: "ok" },
  },
  [],
);
assert.deepEqual(
  [...extra.graph.get("templates:Base")],
  ["settings:hello", "pages:2", "packages:Stamp", "snippets:Hello"],
);
const mediaGraph = ctx.inventory(
  {
    templates: { Base: "[[$Cover]]" },
    chunks: { Cover: "/media/12/thumb" },
    pages: [{ id: 7, template: "Base", fields: { photos: "[]" } }],
    variables: { photos: { kind: "blocks" } },
    block_library: { Set: { field: "photos", data: "/media/9" } },
  },
  [],
).graph;
assert.equal(ctx.impact(mediaGraph, "media:12", true).depth.get("pages:7"), 3);
assert.equal(ctx.impact(mediaGraph, "media:9", true).depth.get("pages:7"), 3);
assert.equal(ctx.impact(mediaGraph, "media:1", true).depth.size, 0);
console.log("Impact paths OK");
const links = {
  version: 2,
  pages: [
    {
      id: 2,
      content:
        '[ok](/about?x) [redirect](/old) [missing](/bad) <a href="/private">x</a>',
    },
    { id: 4, content: "[cross](/about)" },
  ],
  templates: { Base: "[[~3]] [[~2]]" },
  chunks: {},
  redirects: { "/old": { target: 2 } },
};
const routes = {
  version: 2,
  routes: [
    [1, "/", true],
    [2, "/about", true],
    [3, "/private", false],
    [4, "//example.org/", true],
  ],
};
assert.deepEqual(
  Array.from(ctx.brokenLinks(links, routes), (p) => p[1]),
  ["/bad", "/private", "//example.org/about", "#3"],
);
console.log("Internal links OK");
vm.runInContext(
  require("node:fs").readFileSync("resources/js/manager/lines.js", "utf8"),
  ctx,
);
assert.equal(
  JSON.stringify(ctx.lineChanges("A\nB\nC", "A\nD\nC")),
  JSON.stringify([
    ["-", 2, "B"],
    ["+", 2, "D"],
  ]),
);
assert.equal(ctx.lineChanges("x\n".repeat(1500), "y\n".repeat(1500)), null);
assert.equal(ctx.lineChanges("X", "X").length, 0);
const createCSV = `key,parent,slug,template,title,content
2,1,"'child","'Base","'Child","'Text"
1,0,"'parent","'Base","'Section","'Body"`;
const created = ctx.csvNew(createCSV, fixture, 1);
assert.equal(created[0].parent, created[1].id);
assert.equal(created[1].parent, 1);
assert(!created[0].published);
for (const invalid of [
  createCSV.replace("2,1", "2,9"),
  createCSV.replace("2,1", "1,0"),
])
  assert.throws(() => ctx.csvNew(invalid, fixture, 1));
const search = {
  templates: { Base: "one one" },
  chunks: { card: "one", other: "One" },
  element_files: { "chunks:card": "test.html" },
};
const changes = ctx.replacementPlan(search, "one", "$&");
assert.equal(changes.length, 1);
assert.equal(changes[0].after, "$& $&");
assert.equal(search.templates.Base, "one one");
assert.throws(() => ctx.replacementPlan(search, "", "x"));
assert.throws(() =>
  ctx.replacementPlan(
    { templates: { Base: "x".repeat(2000) } },
    "x",
    "z".repeat(2000),
  ),
);
console.log("CSV, source replacement and line comparison OK");
