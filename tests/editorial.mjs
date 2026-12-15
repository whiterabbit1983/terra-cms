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
  await p.evaluate(() =>
    document.querySelector('nav [data-tab="templates"]').click(),
  );
  await p.waitForSelector('[data-open="templates:Base"]');
  await p.evaluate(() =>
    document.querySelector('[data-open="pages:1"]').click(),
  );
  await p.waitForSelector("#editorial");
  assert.equal(
    await p.evaluate(() => document.querySelectorAll(".tabGroup").length),
    2,
  );
  await p.evaluate(() => document.querySelector("#rememberTabs").click());
  await p.waitForFunction(() =>
    document
      .querySelector("#status")
      .textContent.includes("Набор вкладок сохранён"),
  );
  await p.evaluate(() => {
    opened = [];
    drawTabs();
    document.querySelector("#recallTabs").click();
  });
  await p.waitForSelector('[data-open="templates:Base"]');
  const code = await b.newPage();
  code.setDefaultTimeout(6000);
  await code.goto(base + "/admin?elements");
  await code.waitForSelector("nav button");
  await code.evaluate(() => document.querySelector("nav button").click());
  await code.waitForSelector("#syntax span");
  assert(
    await code.evaluate(
      () =>
        document.querySelector("#numbers").textContent.startsWith("1") &&
        !document.querySelector("#syntax script"),
    ),
  );
  await code.evaluate(() => {
    const source = document.querySelector("#codeBox textarea");
    source.value = "[[$Foo";
    source.setSelectionRange(6, 6);
    document.querySelector("#complete").click();
  });
  await code.waitForSelector("#choices button");
  assert(
    await code.evaluate(() => {
      document.querySelector("#choices button").click();
      const result = source.value;
      source.value = active.source;
      source.oninput();
      return result === "[[$Footer]]";
    }),
  );
  await code.close();
  const key = await p.evaluate(
    async () =>
      (await action("create", { name: "journalist", role: "editor" })).key,
  );
  const ctx = await b.createBrowserContext();
  const v = await ctx.newPage();
  v.setDefaultTimeout(5000);
  v.on("pageerror", (e) => {
    console.log(e.message);
    process.exitCode = 1;
  });
  await v.goto(base + "/admin");
  await v.type("input", key);
  await v.click("button");
  await v.waitForSelector("#name");
  const click = async (page, text) => {
    await page.waitForFunction(
      (t) =>
        Array.from(document.querySelectorAll("#panel button")).some(
          (btn) => btn.textContent === t,
        ),
      {},
      text,
    );
    await page.evaluate(
      (t) =>
        Array.from(document.querySelectorAll("#panel button"))
          .find((btn) => btn.textContent === t)
          .click(),
      text,
    );
  };
  for (const page of [p, v])
    page.on("dialog", async (d) => {
      if (d.type() !== "confirm") {
        console.error(d.message());
        process.exitCode = 1;
      }
      await d.accept();
    });
  await v.evaluate(() => document.querySelector("#editorial").click());
  await v.waitForSelector('#panel textarea[aria-label="Рабочий текст"]');
  await v.evaluate(
    () =>
      (document.querySelector("#panel textarea").value = "Editorial Firefox"),
  );
  await click(v, "Сохранить черновик");
  await click(v, "На проверку");
  await v.waitForFunction(() =>
    document.querySelector("#panel").textContent.includes("На проверке"),
  );
  assert(
    !(await v.evaluate(() =>
      document.querySelector("#panel").textContent.includes("Согласовать"),
    )),
  );
  const publicHome = async () => await (await fetch(base + "/")).text();
  assert(!(await publicHome()).includes("Editorial Firefox"));
  await p.evaluate(() => document.querySelector("#editorial").click());
  await click(p, "Согласовать");
  await click(p, "Опубликовать");
  await p.waitForFunction(
    () =>
      !document.querySelector("#panel").open &&
      document.querySelector("#content").value === "Editorial Firefox",
  );
  await p.waitForSelector("#name");
  assert((await publicHome()).includes("Editorial Firefox"));
  for (const [tool, marker] of [
    ["preflight", "Проверки сохранения пройдены"],
    ["calendar", "местному времени"],
    ["impact", "templates:Base"],
    ["links", "Недоступные для гостя"],
    ["unused", "Кандидаты:"],
    ["csv", "Выгрузить CSV"],
  ]) {
    await p.evaluate(
      (t) => document.querySelector('[data-tool="' + t + '"]').click(),
      tool,
    );
    await p.waitForFunction(
      (m) => document.querySelector("#panel").textContent.includes(m),
      {},
      marker,
    );
    await p.evaluate(() => document.querySelector("#panel").close());
  }
  await p.evaluate(() => document.querySelector("#pageVersions").click());
  await click(p, "Выбрать №2");
  await click(p, "Сопоставить с №1");
  await p.waitForFunction(
    () =>
      document.querySelector("#panel").textContent.includes("только чтение") &&
      document
        .querySelector("#panel")
        .textContent.includes("Editorial Firefox"),
  );
  await p.evaluate(() => document.querySelector("#panel").close());
  await p.evaluate(() => document.querySelector('[data-tool="forms"]').click());
  await p.waitForSelector("#coreOrder .row");
  assert(
    await p.evaluate(() => {
      const area = document.querySelector("#coreOrder");
      const first = area.children[0],
        target = area.children[2],
        name = first.textContent;
      const dataTransfer = new DataTransfer();
      first.dispatchEvent(new DragEvent("dragstart", { dataTransfer }));
      target.dispatchEvent(
        new DragEvent("drop", { dataTransfer, cancelable: true }),
      );
      return area.children[2].textContent === name;
    }),
  );
  await p.evaluate(() => {
    document.querySelector("#panel").close();
    document.querySelector('[data-tool="csv"]').click();
  });
  await p.waitForSelector("#panel input[type=file]");
  await p.evaluate(() => {
    const dt = new DataTransfer();
    dt.items.add(
      new File(
        [
          `key,parent,slug,template,title,content
2,1,"'inside","'Base","'Child","'Text"
1,0,"'sectioncsv","'Base","'Parent","'Text"`,
        ],
        "create.csv",
      ),
    );
    document.querySelector("#panel input[type=file]").files = dt.files;
    document.querySelector("#panel input[type=number]").value = 1;
  });
  await click(p, "Создать из CSV");
  await p.waitForSelector("#proposedTree summary");
  assert(
    await p.evaluate(
      () =>
        document
          .querySelectorAll("#proposedTree summary")[1]
          .textContent.includes("/sectioncsv/inside") && !dirty,
    ),
  );
  await p.evaluate(async () => {
    document.querySelector("#panel").close();
    const data = await api("v1/branches", {
      action: "export",
      version: site.version,
      roots: [3],
    });
    document.querySelector('[data-tool="branches"]').click();
    const dt = new DataTransfer();
    dt.items.add(new File([data], "review.json"));
    document.querySelector("#panel input[type=file]").files = dt.files;
    document.querySelector("#panel input[type=number]").value = 2;
  });
  await click(p, "Проверить перенос");
  await p.waitForFunction(() =>
    document
      .querySelector("#proposedTree")
      ?.textContent.includes("/about/routes/pines"),
  );
  await click(p, "Сохранить ветки");
  await p.waitForFunction(
    () => !document.querySelector("#panel").open && site.pages.length === 7,
  );
  assert(
    await p.evaluate(
      () => site.pages.at(-1).parent === 6 && !site.pages.at(-1).published,
    ),
  );
  await p.evaluate(() =>
    document.querySelector('[data-tool="notices"]').click(),
  );
  await p.waitForFunction(() =>
    document
      .querySelector("#panel")
      .textContent.includes("Материал на проверке"),
  );
  await p.evaluate(() => {
    document.querySelector("#panel").close();
    site.variables.heading = {
      template: "",
      kind: "text",
      options: [],
      fallback: "",
    };
    document.querySelector("#editCanvas").click();
  });
  await p.waitForFunction(() =>
    document
      .querySelector("#canvasFrame")
      .contentDocument?.querySelector("[contenteditable=true]"),
  );
  await p.evaluate(() => {
    const node = document
      .querySelector("#canvasFrame")
      .contentDocument.querySelector("[contenteditable=true]");
    const field = node.ownerDocument.querySelector("[data-canvas-tv=heading]");
    field.value = "Inline TV";
    field.dispatchEvent(new Event("input", { bubbles: true }));
    node.textContent = "Edited on canvas";
    node.dispatchEvent(new Event("input", { bubbles: true }));
    document.querySelector("#canvasApply").click();
  });
  assert(
    await p.evaluate(
      () =>
        dirty &&
        site.pages[0].fields.heading === "Inline TV" &&
        site.pages[0].content.includes("Edited on canvas"),
    ),
  );
  assert(!(await publicHome()).includes("Edited on canvas"));
  console.log("Firefox editorial and review panels OK");
} finally {
  await b.close();
}
