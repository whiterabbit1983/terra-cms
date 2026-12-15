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
 const click=async selector=>{await p.waitForSelector(selector);await p.$eval(selector,el=>el.click())};
 await click('[data-tool="media"]');
 await p.waitForSelector("#mediaQuery");
 await p.evaluate(()=>{
 const input=document.querySelector("#list input[type=file]");
 const data=Uint8Array.from(atob("iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAIAAACQd1PeAAAADElEQVR4nGNgYGAAAAAEAAH2FzhVAAAAAElFTkSuQmCC"),c=>c.charCodeAt(0));
 const transfer=new DataTransfer();
 for(const name of ["one","broken","two"])transfer.items.add(new File([name==="broken"?"bad":data],name+".png",{type:"image/png"}));
 input.files=transfer.files;input.dispatchEvent(new Event("change"));
 });
 await p.waitForSelector("#uploadReport");
 assert.equal(await p.$$eval("[data-image-id]",rows=>rows.length),2);
 assert.match(await p.$eval("#uploadReport",el=>el.textContent),/broken.png · ошибка/);
 await p.type("#mediaQuery","one");
 assert.equal(await p.$$eval("[data-image-id]:not([hidden])",rows=>rows.length),1);
 console.log("Firefox library OK");
}finally{await b.close()}
