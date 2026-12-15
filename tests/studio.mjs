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
  p.on("dialog", async (d) => {
    if (d.type() === "alert") {
      console.error(d.message());
      process.exitCode = 1;
    }
    await d.accept(d.type() === "prompt" ? "Feature set" : undefined);
  });
  await p.waitForSelector(".repeat");
  const expected = JSON.parse(fs.readFileSync("demo.json", "utf8")).pages[0]
    .fields.story;
  const planned = JSON.parse(expected);
  const target = JSON.parse(planned[0].children);
  const actual = await p.evaluate(([heading, paragraph]) => {
    const box = document.querySelector(".repeat");
    box.querySelector(':scope > [data-block="@section"]').click();
    const nested = box.querySelector("details .repeat");
    for (const entry of [heading, paragraph]) {
      nested.querySelector('[data-block="' + entry.type + '"]').click();
      const input = [...nested.querySelectorAll("fieldset textarea")].at(-1);
      input.value = entry.text;
      input.dispatchEvent(new Event("input", { bubbles: true }));
    }
    for (const [name, value] of [
      ["padding", "medium"],
      ["align", "center"],
    ]) {
      const select = box.querySelector('[data-style="' + name + '"]');
      select.value = value;
      select.dispatchEvent(new Event("change", { bubbles: true }));
    }
    const color = box.querySelector("input[type=color]");
    color.value = "#f3e7d6";
    color.dispatchEvent(new Event("input", { bubbles: true }));
    box.querySelector(":scope > .openBlocks").click();
    document.querySelector(".linkBlock").click();
    return JSON.parse(site.pages[0].fields.story);
  }, target);
  assert.deepEqual(actual, planned);
  await p.evaluate(() => document.querySelector("#save").click());
  await p.waitForFunction(() => !dirty && site.version === 2);
  console.log("Studio rebuilt in Firefox");
} finally {
  await b.close();
}
