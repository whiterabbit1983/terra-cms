const assert = require("node:assert/strict");
const source = require("node:fs").readFileSync(
  "resources/js/manager/seo.js",
  "utf8",
);
const { proposedSlug, seoPlan, snippetData, seoDuplicates, orphanCandidates } =
  new Function(
    source +
      ";return {proposedSlug,seoPlan,snippetData,seoDuplicates,orphanCandidates}",
  )();
const page = { id: 6, parent: 1 };
assert.equal(proposedSlug("Ёлка и чай! Café", page, []), "yolka-i-chay-cafe");
assert.equal(proposedSlug("Admin", page, []), "admin-2");
assert.equal(proposedSlug("Я", page, [{ parent: 1, slug: "ya" }]), "ya-2");
assert.equal(proposedSlug("!", page, []), "page-6");
assert.equal(
  proposedSlug("О Terra CMS", page, [], { separator: "_", append_id: true }),
  "o_terra_cms_6",
);
const input = { pages: [{ id: 2, seo: { canonical: "preserved" } }] };
const next = seoPlan(
  input,
  new Map([[2, { title: "One", description: "Two" }]]),
);
assert.equal(next.pages[0].seo.canonical, "preserved");
assert.equal(input.pages[0].seo.title, undefined);
assert.throws(() =>
  seoPlan(input, new Map([[3, { title: "", description: "" }]])),
);
assert.deepEqual(
  snippetData(
    { pages: [{ id: 1 }], crawlers: { 1: { origin: "https://site.test" } } },
    { ...page, title: "Post", slug: "post", format: "html" },
  ),
  { title: "Post", description: "", url: "https://site.test/post.html" },
);
const fixture = {
  version: 1,
  pages: [1, 2, 3, 4, 5].map((id) => ({
    id,
    title: " Page ",
    seo: { description: " Hello ", noindex: id === 4 },
  })),
};
fixture.pages[1].title = "PAGE";
const report = {
  version: 1,
  routes: [
    [1, "/", true],
    [2, "/news", true],
    [3, "//other.site/", true],
    [4, "/hidden", true],
    [5, "/private", false],
  ],
};
assert.deepEqual(
  seoDuplicates(fixture, report).map((g) => g.ids),
  [
    [1, 2],
    [1, 2],
  ],
);
assert.throws(() => seoDuplicates(fixture, { version: 2 }));
fixture.pages[3].content = "[self](/hidden)";
fixture.pages[0].template = "Root";
fixture.templates = { Root: "[[$Links]]" };
fixture.chunks = { Links: "[[$Links]] [[~2]]" };
assert.deepEqual(
  orphanCandidates(fixture, report).map((x) => x.p.id),
  [4],
);
fixture.pages[0].content = "[Go](/hidden?x=1)";
assert.deepEqual(orphanCandidates(fixture, report), []);
console.log("Address suggestions and SEO batch OK");
