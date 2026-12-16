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
    console.log(e.stack || e.message);
    process.exitCode = 1;
  });
  await p.goto(base + "/admin");
  await p.type("input", fs.readFileSync("storage/admin.key", "utf8").trim());
  await p.click("button");
  await p.waitForSelector("#name");
  const click = async (selector) => {
    await p.waitForFunction((s) => !!document.querySelector(s), {}, selector);
    await p.evaluate((s) => document.querySelector(s).click(), selector);
  };
  p.on("dialog", async (d) => {
    console.error(d.message());
    process.exitCode = 1;
    await d.dismiss();
  });
  const marker = () =>
    p.evaluate(async () => {
      const html = await (await fetch("/")).text();
      return (
        new DOMParser().parseFromString(html, "text/html").body.dataset.theme ||
        ""
      );
    });
  let old = "";
  for (const name of ["Folio", "Orbit"]) {
    await click('[data-tool="packages"]');
    await click("#websiteThemes");
    await p.waitForSelector("#themesFilter");
    await p.type("#themesFilter", name);
    assert.equal(
      await p.$$eval("[data-theme-card]:not([hidden])", (els) => els.length),
      1,
    );
    await click("[data-review-theme=" + name + "]");
    await click("#installTheme");
    // Wait for the sandbox document itself, not just the srcdoc attribute.
    await p.evaluate(() => {
      document.querySelector("#panel").addEventListener(
        "load",
        (event) => {
          if (event.target instanceof HTMLIFrameElement)
            event.target.dataset.loaded = "1";
        },
        true,
      );
    });
    await click("[data-preview-theme=" + name + "]");
    await p.waitForFunction(
      (n) =>
        [...document.querySelectorAll("#panel iframe")].some(
          (el) =>
            el.dataset.loaded === "1" &&
            el.title === n &&
            el.getAttribute("sandbox") === "" &&
            el.srcdoc.includes('data-theme="' + n + '"'),
        ),
      {},
      name,
    );
    assert.equal(await marker(), old);
    await click("[data-activate-theme=" + name + "]");
    await click("#applyThemePlan");
    await p.waitForSelector("#panel:not([open])");
    assert.equal(await marker(), name);
    old = name;
  }
  console.log("Firefox theme catalog and switching OK");
} finally {
  await b.close();
}
