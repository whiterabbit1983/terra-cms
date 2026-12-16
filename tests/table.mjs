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
  let sharedReview = false;
  p.on("dialog", async (d) => {
    if (sharedReview && d.message().startsWith("Изменить общий набор")) {
      sharedReview = false;
      return d.accept();
    }
    console.error(d.message());
    process.exitCode = 1;
    await d.dismiss();
  });
  const seen = [];
  p.on("request", (r) => seen.push(new URL(r.url()).pathname));
  await p.goto(base + "/admin?table");
  await p.waitForSelector("#rows a");
  assert.equal(await p.$$eval("#rows tr", (x) => x.length), 5);
  await p.type("#q", "about");
  await click("#find");
  await p.waitForFunction(
    () => document.querySelectorAll("#rows tr").length === 1,
  );
  await click("#saveView");
  await p.waitForFunction(() =>
    document.querySelector("#status").textContent.includes("сохранена"),
  );
  await p.evaluate(() => (document.querySelector("#q").value = ""));
  await click("#loadView");
  await p.waitForFunction(() => document.querySelector("#q").value === "about");
  await click("#rows a");
  await p.waitForSelector("#editor[open]");
  assert.ok(!seen.includes("/admin/v1/elements"));
  await click("#sources summary");
  await p.waitForSelector("#keys option");
  await click("#sourceRead");
  await p.waitForFunction(
    () => document.querySelector("#sourceText").textContent.length > 0,
  );
  await p.evaluate(() => {
    const form = document.querySelector("#document");
    form.elements.title.value = "Table edited";
    form.elements.content.value = "Before queue";
    form.requestSubmit();
  });
  await p.waitForFunction(() => !busy && version === 2);
  await p.evaluate(() => {
    const form = document.querySelector("#seo");
    form.elements.menutitle.value = "Label";
    form.requestSubmit();
  });
  await p.waitForFunction(() => !busy && version === 3);
  assert.ok(!seen.includes("/admin/v1/blocks/2"));
  await click("details:has(#tvEdit) summary");
  await click("#blockLoad");
  await click("#blockFields button");
  await click("#blockRows button");
  await p.type("#blockRows textarea", "Chapter");
  await p.evaluate(() =>
    [...document.querySelectorAll("#blockRows>button")]
      .find((b) => b.textContent === "+ Секция")
      .click(),
  );
  await click("#blockRows details button");
  await p.type("#blockRows details textarea", "Nested");
  await p.select('#blockRows [data-style="padding"]', "medium");
  for (const label of ["Связать: Promo", "Отвязать"])
    await p.evaluate(
      (label) =>
        [...document.querySelectorAll("#blockRows button")]
          .find((b) => b.textContent === label)
          .click(),
      label,
    );
  await p.waitForFunction(
    () =>
      JSON.parse(document.querySelector("#tvValue").value).at(-1).text ===
      "Linked promo",
  );
  await click("#blockProof");
  await p.waitForFunction(() =>
    document.querySelector("#proofArea iframe")?.srcdoc.includes("Nested"),
  );
  assert.ok(
    await p.evaluate(() =>
      document
        .querySelector("#proofArea iframe")
        .srcdoc.includes("padding:1.5rem"),
    ),
  );
  assert.ok(!(await (await fetch(base + "/about")).text()).includes("Nested"));
  await p.evaluate(() => document.querySelector("#tvEdit").requestSubmit());
  await p.waitForFunction(() => !busy && version === 4);
  assert.equal(
    await p.evaluate(() => JSON.parse(current.fields.story)[0].text),
    "Chapter",
  );
  await click('#blockRows [data-shared="Promo"]');
  // Opening the dialog waits for a separate composition request.
  const sharedText = "#sharedDialog textarea:not([hidden])";
  await p.waitForSelector(sharedText, { visible: true });
  await p.type(sharedText, " updated");
  sharedReview = true;
  await p.evaluate(() =>
    document.querySelector("#sharedDialog > button").click(),
  );
  await p.waitForFunction(
    () => version === 5 && !document.querySelector("#sharedDialog"),
  );
  await click("#close");
  await click("#bulk summary");
  await p.type("#first", "Before");
  await p.type("#second", "After");
  await click("#review button");
  await p.waitForSelector("#enqueue:not([hidden])");
  await click("#enqueue");
  await p.waitForSelector('#jobs [data-state="done"]', { timeout: 15000 });
  assert.ok(!seen.includes("/admin/site"));
  assert.ok(
    (await (await fetch(base + "/about")).text()).includes("After queue"),
  );
  console.log("Firefox server workspace, deferred source and queued commit OK");
} finally {
  await b.close();
}
