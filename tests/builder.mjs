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
  await p.evaluate(() => {
    site.variables.story = {
      kind: "blocks",
      options: [],
      template: "",
      fallback: "",
    };
    site.templates.Base += "[[Blocks? &field=\x60story\x60]]";
    site.pages[0].fields.story = JSON.stringify([
      { type: "paragraph", text: "First" },
      { type: "heading", text: "Second" },
    ]);
    draw();
  });
  await p.waitForSelector(".repeat legend[draggable=true]");
  assert(
    await p.evaluate(() => {
      const cards = document.querySelectorAll(".repeat > fieldset");
      const dataTransfer = new DataTransfer();
      cards[0]
        .querySelector("legend")
        .dispatchEvent(new DragEvent("dragstart", { dataTransfer }));
      cards[1].dispatchEvent(
        new DragEvent("drop", { dataTransfer, cancelable: true }),
      );
      return JSON.parse(site.pages[0].fields.story)[0].text === "Second";
    }),
  );
  await p.evaluate(() =>
    document.querySelector('[data-block="@section"]').click(),
  );
  await p.evaluate(() =>
    document.querySelector('.repeat details [data-block="columns2"]').click(),
  );
  assert(
    await p.evaluate(async () => {
      const result = await api("preview", { site, id: key });
      return result.includes(
        '<section class="terra-group"><div class="terra-columns"',
      );
    }),
  );
  await p.select('[data-style="align"]', "center");
  assert(
    await p.evaluate(async () => {
      const result = await api("preview", { site, id: key });
      const invalid = structuredClone(site),
        rows = JSON.parse(invalid.pages[0].fields.story);
      rows[2].background = "#fff;display:none";
      invalid.pages[0].fields.story = JSON.stringify(rows);
      try {
        await api("preview", { site: invalid, id: key });
        return false;
      } catch (e) {
        return e.status === 422 && result.includes("text-align:center;");
      }
    }),
  );
  assert(
    await p.evaluate(async () => {
      document.querySelector('[data-device="phone"]').click();
      const result = await api("preview", { site, id: key });
      return (
        result.includes('class="terra-group terra-hide-phone"') &&
        result.includes("@media(width < 600px)")
      );
    }),
  );
  await p.evaluate(() => {
    const picks = document
      .querySelector(".repeat")
      .querySelectorAll(":scope > fieldset > .row > label > .selectBlock");
    picks[0].click();
    picks[2].click();
    document
      .querySelector(".repeat")
      .querySelector(":scope > .saveSelected")
      .click();
  });
  await p.waitForFunction(() => site.block_library?.["Feature set"]);
  const selection = await p.evaluate(() =>
    JSON.parse(site.block_library["Feature set"].data),
  );
  assert.deepEqual(
    selection.map((r) => r.type),
    ["heading", "@section"],
  );
  assert.equal(selection[1].phone, "hide");
  assert(
    await p.evaluate(async () => {
      document
        .querySelector(".repeat")
        .querySelector(":scope > .openBlocks")
        .click();
      document.querySelector(".linkBlock").click();
      const kit = site.block_library["Feature set"];
      kit.data = JSON.stringify([{ type: "paragraph", text: "Shared update" }]);
      const html = await api("preview", { site, id: key });
      const broken = structuredClone(site);
      broken.block_library = {};
      try {
        await api("preview", { site: broken, id: key });
        return false;
      } catch (e) {
        return e.status === 422 && html.includes("Shared update");
      }
    }),
  );
  await p.evaluate(() => document.querySelector(".previewBlocks").click());
  await p.waitForFunction(() =>
    document
      .querySelector(".repeat iframe")
      ?.srcdoc.includes("<h2>Second</h2><p>First</p>"),
  );
  assert(
    await p.evaluate(
      () =>
        document.querySelector(".repeat iframe").getAttribute("sandbox") === "",
    ),
  );
  console.log("Builder workflow OK");
} finally {
  await b.close();
}
