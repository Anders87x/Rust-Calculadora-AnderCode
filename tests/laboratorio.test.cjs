const {test} = require("node:test");
const assert = require("node:assert/strict");
const fs = require("node:fs");
const path = require("node:path");
const topics = require("../web/laboratorio/lessons.json");
const {matches, codeBytes, playgroundUrl, createSession, runRust} = require("../web/laboratorio/app.js");
const lessons = topics.flatMap(t => t.lessons);
test("13 temas, 39 ejemplos únicos, completos y con retos", () => {
    assert.equal(topics.length, 13);
    assert.deepEqual(topics.map(t => t.id), ["fundamentos","tipos","cadenas","operadores","condicionales","bucles","colecciones","funciones","memoria","estructuras","errores","funcional","iteradores"]);
    assert.equal(lessons.length, 39);
    assert.equal(new Set(lessons.map(l => l.id)).size, 39);
    for (const topic of topics) {
        assert.equal(topic.lessons.length, 3);
        for (const l of topic.lessons) {
            for (const key of ["id","title","description","code","expected","challenge"]) assert(l[key].trim(), l.id + ": " + key);
            assert.match(l.code, /fn main\(\)/);
            assert(codeBytes(l.code) <= 8192);
        }
    }
});
test("búsqueda sin tildes y sesión de borradores independiente", () => {
    assert(matches(topics[3], topics[3].lessons[0], "aritmeticos"));
    assert(matches(topics[8], topics[8].lessons[0], "memoria"));
    assert(!matches(topics[0], topics[0].lessons[0], "hashmap"));
    const session = createSession(topics);
    session.edit("fn main() { println!(\"Hola\"); }");
    session.select(lessons[1].id);
    assert.equal(session.code(), lessons[1].code);
    session.select(lessons[0].id);
    assert.match(session.code(), /Hola/);
    session.reset();
    assert.equal(session.code(), lessons[0].code);
});
test("enlace oficial respeta el código y tamaño", () => {
    const source = 'fn main() { println!("á & #"); }';
    const url = new URL(playgroundUrl(source));
    assert.equal(url.origin, "https://play.rust-lang.org");
    assert.equal(url.searchParams.get("edition"), "2024");
    assert.equal(url.searchParams.get("code"), source);
    assert.equal(new URL(playgroundUrl("á".repeat(8192))).searchParams.has("code"), false);
    assert.equal(codeBytes("á"), 2);
});
test("solicitud real, salida y errores del compilador", async () => {
    const code = "fn main() {}";
    for (const success of [true, false]) {
        const result = await runRust(code, async (url, options) => {
            assert.equal(url, "/api/laboratorio/ejecutar");
            assert.equal(options.method, "POST");
            assert.deepEqual(JSON.parse(options.body), {code});
            return {ok: true, json: async () => ({success, stdout: success ? "hola" : "", stderr: success ? "" : "error[E0308]"})};
        });
        assert.equal(result.success, success);
        assert.equal(result.stderr, success ? "" : "error[E0308]");
    }
});
test("valida entradas y respuestas HTTP sin simular resultados", async () => {
    const never = async () => { throw new Error("No debería contactar al servidor"); };
    await assert.rejects(runRust(" ", never), /8192/);
    await assert.rejects(runRust("á".repeat(4097), never), /8192/);
    await assert.rejects(runRust("\u0000".repeat(8192), never), /JSON/);
    await assert.rejects(runRust("fn main() {}", async () => ({ok: false, json: async () => ({error: "Ocupado"})})), /Ocupado/);
    await assert.rejects(runRust("fn main() {}", async () => ({ok: true, json: async () => ({success: true})})), /formato/);
});
test("landing y recursos locales accesibles", () => {
    const portal = fs.readFileSync(path.join(__dirname,"../web/portal/index.html"),"utf8");
    assert(portal.includes('id="laboratorio"'));
    assert(portal.includes('href="/laboratorio"'));
    const page = fs.readFileSync(path.join(__dirname,"../web/laboratorio/index.html"),"utf8");
    for(const id of ["editor","run","copy","reset","search","expected","stdout","stderr","prev","next","challenge"]) assert(page.includes('id="'+id+'"'), id);
    assert(page.includes("/laboratorio.js"));
    assert(page.includes("/laboratorio.css"));
    assert(page.includes("no introduzcas contraseñas"));
});
