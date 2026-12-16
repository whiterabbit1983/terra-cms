import { createRequire } from "node:module";
const puppeteer = createRequire(import.meta.url)("puppeteer-core");
const base = process.argv[2];
if (!/^http:\/\/127\.0\.0\.1:\d+$/.test(base))
  throw Error("Use tests/browser.py");
import fs from "node:fs";
import assert from "node:assert/strict";
const b = await puppeteer.launch({
  browser: "firefox",
  executablePath: "/usr/bin/firefox",
  headless: true,
});
try {
  const p = await b.newPage();
  p.setDefaultTimeout(5000);
  p.on("pageerror", (e) => {
    console.log(e.message);
    process.exitCode = 1;
  });
  await p.goto(base + "/admin");
  await p.type("input", fs.readFileSync("storage/admin.key", "utf8").trim());
  await p.click("button");
  await p.waitForSelector("#name");
  const click = async (selector) => {
    await p.waitForSelector(selector);
    await p.$eval(selector, (el) => el.click());
  };
  p.on("dialog", async (d) => {
    console.error(d.message());
    process.exitCode = 1;
    await d.dismiss();
  });
  await p.evaluate(() => {
    site.chunks.QRow = "item:[[+id]];";
    site.chunks.QGroup = "group:[[+group]];";
    site.variables.price = {
      kind: "number",
      template: "",
      fallback: "1",
      options: [],
    };
    site.variables.kind = {
      kind: "select",
      template: "",
      fallback: "T",
      options: ["T", "Q"],
    };
    for (const page of site.pages) {
      page.fields.price = String(page.id * 3);
      page.fields.kind = "T";
    }
  });
  await click('[data-tool="catalogFilter"]');
  await click("#queryBuilder");
  await p.waitForSelector("#query-tpl");
  const select = async (id, ...values) =>
    p.$eval(
      "#query-" + id,
      (el, values) => {
        for (const option of el.options)
          option.selected = values.includes(option.value);
        el.dispatchEvent(new Event("input", { bubbles: true }));
      },
      values,
    );
  await select("tpl", "QRow");
  await select("sort", "tv.price");
  await select("sort2", "-id");
  await select("group", "kind");
  await select("groupTpl", "QGroup");
  await select("filters", "kind", "price");
  await select("paginate", "1");
  await select("arrows", "1");
  await p.$eval("#query-limit", (el) => (el.value = "1"));
  await click("#buildListing");
  const tag = await p.$eval("#queryResult", (el) => el.value);
  for (const part of [
    "[[Catalog?",
    "&sort=`tv.price,-id`",
    "&group=`kind`",
    "&paginate=`1`",
  ])
    assert.ok(tag.includes(part), tag);
  await click("#previewListing");
  await p.waitForFunction(() =>
    document.querySelector("#panel iframe")?.srcdoc.includes("group:T;item:2;"),
  );
  const rendered = await p.$eval("#panel iframe", (el) => [
    el.getAttribute("sandbox"),
    el.srcdoc,
  ]);
  assert.equal(rendered[0], "");
  assert.ok(
    rendered[1].includes('rel="next"') && rendered[1].includes("terra-catalog"),
  );
  assert.equal(
    await p.evaluate(async () =>
      Object.hasOwn(JSON.parse(await api("site")).chunks, "QRow"),
    ),
    false,
  );
  console.log("Firefox query builder and sandbox OK");
} finally {
  await b.close();
}
