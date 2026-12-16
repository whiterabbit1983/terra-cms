const assert = require("node:assert/strict");
const source = require("node:fs").readFileSync(
  "resources/js/manager/seo.js",
  "utf8",
);
const { proposedSlug, seoPlan, snippetData } = new Function(
  source + ";return {proposedSlug,seoPlan,snippetData}",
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
console.log("Address suggestions and SEO batch OK");
