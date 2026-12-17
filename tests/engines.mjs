import { createRequire } from "node:module";
import { readFileSync } from "node:fs";
import assert from "node:assert/strict";
const require = createRequire(import.meta.url);
const playwright = require("playwright");
const { AxeBuilder } = require("@axe-core/playwright");
const base = process.argv[2];
assert.match(base, /^http:\/\/127\.0\.0\.1:\d+$/);
const password = readFileSync("storage/admin.key", "utf8").trim();
const issues = [];
for (const name of ["chromium", "webkit", "firefox"]) {
  const b = await playwright[name].launch({
    executablePath: process.env["PW_" + name.toUpperCase()],
  });
  try {
    const context = await b.newContext();
    const p = await context.newPage();
    p.setDefaultTimeout(15000);
    p.on("pageerror", e => issues.push([name, e.message]));
    async function check(screen) {
      assert.equal(await p.locator("html").getAttribute("lang"), "en");
      assert(!(await p.content()).match(/@@\w+@@/));
      if (name !== "chromium") return;
      const result = await new AxeBuilder({page:p}).withTags(["wcag2a","wcag2aa","wcag21a","wcag21aa"]).analyze();
      for (const v of result.violations)
        issues.push([screen, v.id, ...v.nodes.slice(0,5).map(n => n.target.join(" "))]);
    }
    await p.goto(base + "/admin?workspace&lang=en");
    await check("login");
    await p.locator("[type=password]").fill(password);
    await p.keyboard.press("Enter");
    await p.locator("#name").waitFor();
    assert.equal(await p.locator("#save").innerText(), "Save all");
    await p.locator(".skip").focus();
    await p.keyboard.press("Enter");
    await p.waitForFunction(() => document.activeElement.id === "editor");
    // Do not tear down the manager while its initial team request is in flight.
    // WebKit reports an aborted same-origin fetch as an access control error.
    await p.waitForLoadState("networkidle");
    await check("workspace");
    for (const [mode, selector] of Object.entries({
      table:"tbody tr",tree:"#tree button",elements:"nav button",sections:"h1",
    })) {
      await p.goto(base + "/admin?" + mode + "&lang=en");
      await p.locator(selector).first().waitFor();
      await check(mode);
    }
    await p.goto(base + "/admin?table&lang=ru");
    assert.equal(await p.locator("h1").innerText(), "Ресурсы");
    console.log(name, b.version(), "manager navigation OK");
  } finally { await b.close(); }
}
assert.deepEqual(issues, []);
