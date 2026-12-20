const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const {buildHistory, sendChat, fetchStatus, fetchConfiguration, displayOptions, byteLength, MODEL} = require("../web/ollama/app.js");

test("mensaje inicial, contexto y límites por pares", () => {
    assert.deepEqual(buildHistory([], " Hola "), [{role:"user",content:"Hola"}]);
    const previous = Array.from({length:8}, (_,i) => [{role:"user",content:"Pregunta "+i},{role:"assistant",content:"Respuesta "+i,duration_ms:123}]).flat();
    const result = buildHistory(previous,"Seguimiento");
    assert.equal(result.length,11);
    assert.equal(result[0].content,"Pregunta 3");
    assert.deepEqual(result.at(-1),{role:"user",content:"Seguimiento"});
    assert.equal(result[1].duration_ms,undefined);
    const large = [{role:"user",content:"x".repeat(6000)},{role:"assistant",content:"a".repeat(6000)}];
    assert.equal(buildHistory(large,"x".repeat(1000)).length,1);
    assert.throws(()=>buildHistory([],"á".repeat(2049)),/4096/);
    assert.throws(()=>buildHistory([]," "),/4096/);
    assert.equal(byteLength("á"),2);
});

test("verifica el modelo mediante Rust, no desde el navegador", async () => {
    for (const model_available of [true,false]) {
        const data = await fetchStatus(async(url,opts) => {
            assert.equal(url,"/api/ollama/estado"); assert.equal(opts.cache,"no-store");
            return {ok:true,json:async()=>({online:true,model:MODEL,model_available})};
        });
        assert.equal(data.model_available,model_available);
    }
    await assert.rejects(fetchStatus(async()=>({ok:false,json:async()=>({error:"Ollama no disponible"})})),/Ollama no disponible/);
});

test("chat envía exclusivamente mensajes y consume respuesta real", async () => {
    const messages = buildHistory([],"Hola");
    const data = await sendChat(messages,async(url,opts)=>{
        assert.equal(url,"/api/ollama/chat"); assert.equal(opts.method,"POST");
        assert.deepEqual(JSON.parse(opts.body),{messages});
        return {ok:true,json:async()=>({model:MODEL,reply:"¡Hola!",duration_ms:250,tokens:3,truncated:false})};
    });
    assert.equal(data.reply,"¡Hola!"); assert.equal(data.tokens,3);
    await assert.rejects(sendChat(messages,async()=>({ok:false,json:async()=>({error:"Conexión rechazada"})})),/Conexión rechazada/);
    await assert.rejects(sendChat(messages,async()=>({ok:true,json:async()=>({model:MODEL,reply:"",duration_ms:0})})),/respuesta válida/);
});

test("obtiene el prompt exacto y configura la vista sin contactar Ollama", async () => {
    const expected = {
        model: MODEL, system_prompt:"Responde en español.\n/no_think", user_suffix:"\n/no_think",
        stream:false, think:false, keep_alive:"2m",
        options:{num_ctx:4096,num_predict:512,temperature:0.2},
        format:{type:"object",required:["respuesta"],properties:{respuesta:{type:"string"}},additionalProperties:false}
    };
    const result = await fetchConfiguration(async(url, options) => {
        assert.equal(url,"/api/ollama/configuracion");
        assert.equal(options.cache,"no-store");
        return {ok:true,json:async()=>expected};
    });
    assert.equal(result.system_prompt,expected.system_prompt);
    const parameters=JSON.parse(displayOptions(result));
    for(const key of ["model","stream","think","keep_alive","options","format"]) assert.deepEqual(parameters[key],expected[key]);
    assert.equal(Object.hasOwn(parameters,"system_prompt"),false);
    await assert.rejects(fetchConfiguration(async()=>({ok:true,json:async()=>({...expected,system_prompt:""})})),/configuración/);
    await assert.rejects(fetchConfiguration(async()=>({ok:false,json:async()=>({error:"Servidor no disponible"})})),/Servidor no disponible/);
});

test("recursos locales y enlaces del portal", ()=>{
    const portal=fs.readFileSync(path.join(__dirname,"../web/portal/index.html"),"utf8");
    assert(portal.includes('id="ollama"')); assert(portal.includes('href="/ollama"'));
    const page=fs.readFileSync(path.join(__dirname,"../web/ollama/index.html"),"utf8");
    for(const id of ["connection-status","check","prompt","chat-form","messages","send","waiting","error","new-chat","system-config","system-prompt","copy-system-prompt","model-options","user-suffix","retry-config"])assert(page.includes('id="'+id+'"'),id);
    assert(page.includes("/ollama.js"));assert(page.includes("/ollama.css"));
    assert(!page.includes('src="http'));
});
