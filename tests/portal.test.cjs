const {test}=require("node:test");
const assert=require("node:assert/strict");
const fs=require("node:fs");
const path=require("node:path");
const vm=require("node:vm");
const portal=path.join(__dirname,"../web/portal");
const html=fs.readFileSync(path.join(portal,"index.html"),"utf8");

test("la landing enlaza todos los proyectos y conserva anclas únicas",()=>{
  const ids=[...html.matchAll(/\bid="([^"]+)"/g)].map(m=>m[1]);
  assert.equal(ids.length,new Set(ids).size,"ID duplicado");
  for(const anchor of html.matchAll(/\bhref="#([^"]+)"/g)) assert(ids.includes(anchor[1]),"ancla sin destino: "+anchor[1]);
  for(const section of ["calculadora","kanban","pokedex","chispa","escritorio","api"])assert(ids.includes(section),section);
  for(const route of ["/kanban","/pokemon","/juego","/swagger-ui/","/api/juego/nivel","/api-docs/openapi.json"])assert(html.includes('href="'+route+'"'),route);
  assert.equal([...html.matchAll(/\bdata-key="/g)].length,20);
  for(const id of ["demo","keypad","result","expression","calc-message","server-status"])assert(ids.includes(id),id);
});

test("la presentación del escritorio incluye la cuarta app, Ollama",()=>{
  const desktop=html.match(/<section[^>]+id="escritorio"[\s\S]*?<\/section>/)?.[0];
  assert(desktop);
  for(const name of ["Calculadora","Pokédex","Chispa","IA local","Ollama · Qwen3:4b"])assert(desktop.includes(name),name);
  assert(html.includes('href="#escritorio">Versión de escritorio'));
});

test("los recursos visuales son locales y el logo está atribuido",()=>{
  assert(html.includes('src="/portal/rust-logo.svg"'));
  assert(html.includes('src="/portal/chispa-preview.webp"'));
  assert(html.includes("creativecommons.org/licenses/by/4.0/"));
  assert(html.includes("Rust Project"));
  assert.match(fs.readFileSync(path.join(portal,"assets/rust-logo.svg"),"utf8"),/<svg\b/);
  const preview=fs.readFileSync(path.join(portal,"assets/chispa-preview.webp"));
  assert.equal(preview.subarray(0,4).toString(),"RIFF");
  assert.equal(preview.subarray(8,12).toString(),"WEBP");
});

test("la demo conserva las operaciones HTTP y el botón de limpiar",async()=>{
  const elements=Object.fromEntries(["keypad","demo","result","expression","calc-message","server-status"].map(id=>[id,{
    dataset:{},textContent:"",listeners:{},setAttribute(){},removeAttribute(){},addEventListener(type,fn){this.listeners[type]=fn;}
  }]));
  const requests=[];
  const context=vm.createContext({
    document:{getElementById:id=>elements[id]},
    AbortController,
    fetch:async(url,options)=>{
      if(url==="/api/proyecto")return {ok:true,json:async()=>({status:"online"})};
      assert.equal(url,"/api/calcular");
      const {keys}=JSON.parse(options.body);requests.push(keys);
      return {ok:true,json:async()=>({display:keys.length?"84":"0",expression:keys.length?"12 × 7 =":"",error:null})};
    }
  });
  vm.runInContext(fs.readFileSync(path.join(portal,"app.js"),"utf8"),context);
  const settle=()=>new Promise(r=>setImmediate(r));
  const click=key=>elements.keypad.listeners.click({target:{closest:()=>({dataset:{key}})}});
  await settle();assert.equal(elements["server-status"].dataset.state,"online");
  for(const key of ["1","2","×","7","="]){click(key);await settle();}
  assert.deepEqual(requests.at(-1),["1","2","×","7","="]);
  assert.equal(elements.result.textContent,"84");
  click("C");await settle();assert.deepEqual(requests.at(-1),[]);assert.equal(elements.result.textContent,"0");
});

