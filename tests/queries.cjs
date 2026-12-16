const assert = require("node:assert/strict");
const source = require("node:fs").readFileSync(
  "resources/js/manager/queries.js",
  "utf8",
);
const listingTag = new Function(source + ";return listingTag")();
const base = { parent: "1", tpl: "Item", depth: "2", limit: "10" };
assert.equal(
  listingTag(base),
  "[[Resources? &parent=`1` &tpl=`Item` &depth=`2` &limit=`10`]]",
);
assert.throws(() => listingTag({ ...base, depth: "33" }));
assert.throws(() => listingTag({ ...base, field: "x", equals: "[[Menu]]" }));
assert.match(
  listingTag({ ...base, sort: "tv.price", sort2: "-title" }),
  /sort=`tv.price,-title`/,
);
assert.match(
  listingTag({
    ...base,
    filters: "price",
    paginate: "1",
    radius: "2",
    arrows: "1",
  }),
  /^\[\[Catalog\?.+radius=`2`/,
);
console.log("Query builder OK");
