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
  await p.goto(base + "/admin?workspace&lang=en");
  await p.type("input", fs.readFileSync("storage/admin.key", "utf8").trim());
  await p.click("button");
  await p.waitForSelector("#name");
  assert.equal(await p.$eval("#save", (el) => el.textContent), "Save all");
  assert.equal(
    await p.$eval("#name", (el) => el.value),
    await p.evaluate(() => site.pages[0].title),
  );
  await p.click("#language");
  await p.waitForSelector("html[lang=ru] #name");
  await p.click("#language");
  await p.waitForSelector("html[lang=en] #name");
  assert.equal(
    await p.evaluate(async () => {
      try {
        await prefer("language", "bad");
      } catch (e) {
        return e.status;
      }
    }),
    422,
  );
  await p.click("#theme");
  await p.waitForSelector("html[data-theme=dark]");
  await p.reload();
  await p.waitForSelector("html[data-theme=dark] #name");
  assert.equal(
    await p.$eval("body", (el) => getComputedStyle(el).backgroundColor),
    "rgb(18, 31, 32)",
  );
  await p.setViewport({ width: 1150, height: 840 });
  await p.select("#layout", "right-wide");
  await p.waitForSelector("html[data-layout=right-wide]");
  assert.equal(await p.$eval("aside", (el) => el.offsetWidth), 350);
  await p.click("#sidebar");
  await p.waitForSelector("aside[hidden]");
  await p.reload();
  await p.waitForSelector("aside[hidden]");
  await p.click("#sidebar");
  await p.waitForSelector("aside:not([hidden])");
  await p.waitForSelector("#name");
  await p.keyboard.down("Alt");
  await p.keyboard.press("Digit1");
  await p.keyboard.up("Alt");
  assert.equal(await p.evaluate(() => document.activeElement.id), "filter");
  await p.focus("nav [data-tab=pages]");
  await p.keyboard.press("ArrowRight");
  assert.equal(
    await p.evaluate(() => document.activeElement.dataset.tab),
    "templates",
  );
  await p.keyboard.down("Control");
  await p.keyboard.press("k");
  await p.keyboard.up("Control");
  await p.waitForSelector("#query");
  await p.type("#query", ">chunks");
  await p.waitForSelector("[data-command=chunks]");
  await p.keyboard.press("Enter");
  await p.waitForSelector("#editor textarea.code");
  assert.equal(await p.evaluate(() => tab), "chunks");
  await p.click("#favorites");
  await p.waitForSelector("#pinCurrent");
  await p.click("#pinCurrent");
  await p.waitForSelector("[data-favorite=chunks]");
  await p.click("#pinTool");
  await p.waitForSelector("[data-favorite=tools]");
  await p.keyboard.press("Escape");
  await p.click("#recent");
  await p.waitForSelector("#recordRecent");
  await p.click("#recordRecent");
  await p.waitForSelector("[data-recent=chunks]");
  await p.click("#clearRecent");
  await p.waitForFunction(
    () =>
      document.querySelector("#clearRecent") &&
      !document.querySelector("[data-recent]"),
  );
  await p.keyboard.press("Escape");
  for (const width of [390, 320, 768]) {
    await p.setViewport({ width, height: 800 });
    await p.waitForSelector("aside[hidden]");
    assert.equal(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
      true,
    );
    await p.click("#sidebar");
    await p.waitForSelector("aside:not([hidden])");
    await p.click("nav [data-tab=pages]");
    await p.waitForSelector("aside[hidden]");
    await p.waitForSelector("#name");
    assert.equal(
      await p.evaluate(
        () => document.documentElement.scrollWidth <= innerWidth,
      ),
      true,
    );
  }
  await p.setViewport({ width: 1150, height: 840 });
  await p.waitForSelector("aside:not([hidden])");
  await p.evaluate(() => {
    site.settings ??= {};
    site.settings.tree_child_document = "Child";
    site.templates.Child = "[[*content]]";
  });
  await p.click("#tree button", { button: "right" });
  await p.waitForSelector("#treeActions[open]");
  assert.equal(await p.$$eval("#treeActions button", (all) => all.length), 4);
  await p.click("#treeActions button:nth-child(3)");
  assert.deepEqual(
    await p.evaluate(() => [site.pages.at(-1).parent, site.pages.at(-1).template]),
    [1, "Child"],
  );
  console.log("Workspace OK");
} finally {
  await b.close();
}
