import {createRequire} from "node:module";
import {readFileSync} from "node:fs";
import assert from "node:assert/strict";
const {chromium}=createRequire(import.meta.url)("playwright");
const base=process.argv[2];
assert.match(base,/^http:\/\/127\.0\.0\.1:\d+$/);
const browser=await chromium.launch({executablePath:process.env.PW_CHROMIUM || undefined});
try{
 const page=await browser.newPage({locale:"en-US"});
 page.setDefaultTimeout(5000);
 const errors=[];
 page.on("pageerror",e=>errors.push(e.message));
 await page.goto(base+"/shop");
 await page.getByRole("spinbutton",{name:/Tea/}).fill("1");
 if(process.argv[3]==="preview"){
   assert.ok(await page.locator("button").isDisabled());
   assert.match(await page.locator("output").innerText(),/Preview only/);
 }else{
   await page.getByLabel("Contact").fill("<b>Customer</b>");
   await page.getByRole("button",{name:"Send order"}).click();
   await page.getByText(/Request received:/).waitFor();
   await page.goto(base+"/office");
   await page.getByLabel("Office token").fill(readFileSync(0,"utf8"));
   await page.getByLabel("Section").selectOption("orders");
   await page.getByRole("button",{name:"Load"}).click();
   const row=page.locator("article").filter({hasText:"<b>Customer</b>"});
   await row.getByRole("button",{name:"Accept"}).click();
   await row.getByText(/accepted/).waitFor();
   assert.equal(await row.locator("b").count(),0);
   await page.getByLabel("Section").selectOption("stock");
   await page.getByRole("button",{name:"Load"}).click();
   await page.getByLabel("a",{exact:true}).waitFor();
   assert.equal(await page.getByLabel("a",{exact:true}).inputValue(),"1");
 }
 assert.deepEqual(errors,[]);
 console.log("Chromium shop and office OK",process.argv[3]||"operator");
}finally{await browser.close()}
