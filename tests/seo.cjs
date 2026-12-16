const assert = require("node:assert/strict");
const source = require("node:fs").readFileSync(
  "resources/js/manager/seo.js",
  "utf8",
);
const { proposedSlug } = new Function(source + ";return {proposedSlug}")();
const page = { id: 6, parent: 1 };
assert.equal(proposedSlug("Ёлка и чай! Café", page, []), "yolka-i-chay-cafe");
assert.equal(proposedSlug("Admin", page, []), "admin-2");
assert.equal(proposedSlug("Я", page, [{ parent: 1, slug: "ya" }]), "ya-2");
assert.equal(proposedSlug("!", page, []), "page-6");
console.log("Address suggestions OK");
