"use strict";
for(const section of document.querySelectorAll("[data-terra-model]:not([data-loaded])")){
 section.dataset.loaded="true";
 fetch("/api/records/"+encodeURIComponent(section.dataset.terraModel)).then(r=>r.json()).then(data=>{
   for(const row of data.items){
    const article=document.createElement("article");
    row.forEach((value,i)=>{
     if(value===null||!["h2","h3","p","span","strong","small"].includes(data.tags[i]))return;
     const node=document.createElement(data.tags[i]);node.textContent=String(value);article.append(node);
    });
    section.append(article);
   }
 }).catch(()=>{section.textContent=navigator.language.startsWith("ru")?"Данные недоступны":"Data unavailable"});
}
