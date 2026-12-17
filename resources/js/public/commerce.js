"use strict";
(async () => {
  const ru=navigator.language.startsWith("ru"), t=(en,local)=>ru?local:en;
  const form=document.querySelector("form"), notice=document.querySelector("output");
  const button=form.querySelector("button"), contact=form.querySelector("input");
  const pending=t("Check your connection. Retry with the same details.","Проверьте сеть. Повторите с теми же данными.");
  document.documentElement.lang=ru?"ru":"en";
  document.querySelector("h1").textContent=t("Shop","Магазин");
  document.querySelector("span").textContent=t("Contact","Как с вами связаться");
  button.textContent=t("Send order","Отправить заказ");
  form.onsubmit=e=>e.preventDefault();
  try {
    const response=await fetch("/api/catalog",{cache:"no-store"});
    if(!response.ok)throw Error();
    const catalog=await response.json();
    const money=new Intl.NumberFormat(undefined,{style:"currency",currency:catalog.currency});
    const rows=catalog.items.map(p=>{
      const label=document.createElement("label"), input=document.createElement("input");
      input.type="number";input.value="0";input.min="0";input.max="1000";input.step="1";
      input.disabled=!p.available;
      label.textContent=p.title+" · "+money.format(p.price_minor/100)+(p.available?"":t(" · Sold out"," · Нет в наличии"));
      label.append(input);form.querySelector("section").append(label);
      return {p,input};
    });
    let busy=false, retry;
    function totals(){
      const selected=rows.filter(({input})=>input.valueAsNumber>0);
      const total=selected.reduce((sum,{p,input})=>sum+p.price_minor*input.valueAsNumber,0);
      document.querySelector("#total").textContent=t("Total: ","Итого: ")+money.format(total/100);
      button.disabled=busy||catalog.preview||!selected.length||selected.length>32;
      return Object.fromEntries(selected.map(({p,input})=>[p.sku,input.valueAsNumber]));
    }
    form.oninput=totals;totals();
    if(catalog.preview){notice.textContent=t("Preview only. Orders are disabled.","Предпросмотр. Заказы отключены.");return}
    form.onsubmit=async e=>{
      e.preventDefault();
      if(busy||button.disabled||!contact.value.trim())return;
      const details=JSON.stringify({version:catalog.version,items:totals(),contact:contact.value.trim()});
      if(!retry||retry.details!==details){
        const key=Array.from(crypto.getRandomValues(new Uint8Array(16)),b=>b.toString(16).padStart(2,"0")).join("");
        retry={details,key};
      }
      busy=true;totals();notice.textContent="";
      for(const field of form.querySelectorAll("input"))field.readOnly=true;
      try{
        const r=await fetch("/api/orders",{method:"POST",headers:{"Content-Type":"application/json"},body:JSON.stringify({...JSON.parse(details),request_key:retry.key})});
        if(!r.ok){
          if(r.status===409){notice.textContent=t("Catalog changed. Reload the page.","Каталог изменился. Обновите страницу.");return}
          throw Error();
        }
        const order=await r.json();
        form.hidden=true;
        notice.textContent=t("Request received: ","Заявка принята: ")+order.id;
      }catch{
        notice.textContent=pending;
        busy=false;totals();
        for(const field of form.querySelectorAll("input"))field.readOnly=false;
      }
    };
  }catch{notice.textContent=t("Catalog unavailable.","Каталог недоступен.")}
})();
