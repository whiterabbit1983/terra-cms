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
    if (d.type() === "confirm" && d.message().startsWith("Поместить изменения"))
      return d.accept();
    console.error(d.message());
    process.exitCode = 1;
    await d.dismiss();
  });
  const input = (selector, value) =>
    p.$eval(
      selector,
      (el, v) => {
        el.value = v;
        el.dispatchEvent(new Event("input", { bubbles: true }));
      },
      value,
    );
  const routes = () => click('[data-tool="routes"]');
  const close = () => click("#panel .actions button");
  const save = async () => {
    const version = await p.evaluate(() => site.version);
    await click("#save");
    await p.waitForFunction((v) => site.version > v && !dirty, {}, version);
  };
  await click("#add");
  await input("#name", "Мой раздел");
  assert.equal(await p.$eval("#slug", (e) => e.value), "moy-razdel");
  await input("#slug", "manual");
  await input("#name", "Второй заголовок");
  assert.equal(await p.$eval("#slug", (e) => e.value), "manual");
  await click("#seoFields summary");
  await input("#seo-title", "Snippet <tag>");
  assert.equal(
    await p.$eval("#snippetPreview h3", (el) => el.textContent),
    "Snippet <tag>",
  );
  await click("#seo-container");
  await click("#published");
  await save();
  await routes();
  await click("#rememberUrls");
  await p.evaluate(() =>
    [...document.querySelectorAll("#panel button")]
      .find((el) => el.textContent === "Применить правила URL")
      .click(),
  );
  await close();
  await save();
  await input("#slug", "new-address");
  await save();
  assert.equal(await p.evaluate(() => site.redirects["/manual"]?.target), 6);
  await routes();
  await click("#seoBatch");
  await p.waitForSelector("#reviewSeo");
  for (const id of [1, 2])
    await input('[data-seo-edit="title-' + id + '"]', "Same title");
  await click("#reviewSeo");
  await p.waitForFunction(
    () => !document.querySelector("#panel").open && dirty,
  );
  await save();
  await routes();
  await click("#seoDuplicates");
  await p.waitForFunction(() =>
    document.querySelector("#list").textContent.includes("same title"),
  );
  await close();
  await routes();
  await click("#seoOrphans");
  await p.waitForFunction(() =>
    document.querySelector("#list").textContent.includes("/new-address"),
  );
  assert.equal(
    await p.evaluate(
      async () => new URL((await fetch("/manual")).url).pathname,
    ),
    "/new-address",
  );
  console.log("Firefox SEO, bulk changes and redirect persistence OK");
} finally {
  await b.close();
}
