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
  await click("#resourceGrid");
  const row = '#gridTable input[aria-label="Выбрать #2"]';
  await p.waitForSelector(row);
  await click('#gridCols input[value="menu"]');
  await p.type("#gridQuery", "about");
  assert.equal(await p.$$eval("#gridTable tbody tr", (rs) => rs.length), 1);
  await click("#saveGrid");
  await p.waitForFunction(() => choices.grid1);
  await p.evaluate(() => document.querySelector("#panel").close());
  await click("#resourceGrid");
  await click("#loadGrid");
  assert.equal(await p.$eval("#gridQuery", (el) => el.value), "about");
  assert.equal(
    await p.$eval('#gridCols input[value="menu"]', (el) => el.checked),
    true,
  );
  await click(row);
  await p.evaluate(() => {
    document.querySelector("#gridPlan").parentElement.open = true;
  });

  await p.evaluate(() => {
    const box = document
      .querySelector("#checkReplace")
      .parentElement.querySelectorAll("textarea");
    box[0].value = site.pages.find((item) => item.id === 2).content;
    box[1].value = "GRID_NEW_TEXT";
  });
  await click("#checkReplace");
  await p.waitForSelector("#applyGrid");
  assert.equal(await p.evaluate(() => site.version), 1);
  await click(row);
  assert.equal(await p.$("#applyGrid"), null);
  await click(row);
  await click("#checkReplace");
  await click("#applyGrid");
  await p.waitForFunction(() => site.version === 2 && !panel.open);
  assert.ok(
    (await (await fetch(base + "/about")).text()).includes("GRID_NEW_TEXT"),
  );
  await click("#resourceGrid");
  await click(row);
  await p.evaluate(
    () => (document.querySelector("#gridPlan").parentElement.open = true),
  );
  await click("#checkUndo");
  await click("#applyGrid");
  await p.waitForFunction(() => site.version === 3 && !panel.open);
  assert.ok(
    !(await (await fetch(base + "/about")).text()).includes("GRID_NEW_TEXT"),
  );
  console.log("Firefox table, review invalidation and undo OK");
} finally {
  await b.close();
}
