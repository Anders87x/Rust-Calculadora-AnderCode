"use strict";
const MAX_CODE = 8192;
const utf8 = new TextEncoder();
const normalize = text => text.normalize("NFD").replace(/[\u0300-\u036f]/g, "").toLowerCase();
const matches = (topic, lesson, query) => normalize([topic.title, topic.description, lesson.title, lesson.description].join(" ")).includes(normalize(query.trim()));
const codeBytes = code => utf8.encode(code).length;

function playgroundUrl(code) {
    const url = new URL("https://play.rust-lang.org/");
    url.searchParams.set("edition", "2024");
    const encoded = new URL(url);
    encoded.searchParams.set("code", code);
    return encoded.href.length <= 7000 ? encoded.href : url.href;
}

function createSession(topics) {
    const entries = topics.flatMap(topic => topic.lessons.map(lesson => ({topic, lesson})));
    const drafts = new Map();
    const results = new Map();
    let selected = entries[0]?.lesson.id;
    return {
        entries, drafts, results,
        get current() { return entries.find(entry => entry.lesson.id === selected); },
        select(id) { if (entries.some(entry => entry.lesson.id === id)) selected = id; },
        code(id = selected) { return drafts.get(id) ?? entries.find(entry => entry.lesson.id === id).lesson.code; },
        edit(code) { drafts.set(selected, code); },
        reset() { drafts.delete(selected); results.delete(selected); },
    };
}

async function runRust(code, fetcher = fetch) {
    if (!code.trim() || codeBytes(code) > MAX_CODE) throw new Error("Escribe entre 1 y 8192 bytes de código.");
    const body = JSON.stringify({code});
    if (codeBytes(body) > 16 * 1024) throw new Error("El JSON supera el límite de la solicitud. Reduce el código.");
    const response = await fetcher("/api/laboratorio/ejecutar", {
        method: "POST", headers: {"Content-Type":"application/json"}, body
    });
    const data = await response.json().catch(() => null);
    if (!response.ok) throw new Error(data?.error || "El servidor no pudo procesar la solicitud. Inténtalo más tarde.");
    if (typeof data?.success !== "boolean" || typeof data.stdout !== "string" || typeof data.stderr !== "string") {
        throw new Error("La respuesta del compilador no tiene el formato esperado.");
    }
    return data;
}

if (typeof module !== "undefined" && module.exports) module.exports = {matches, codeBytes, playgroundUrl, createSession, runRust};
if (typeof document !== "undefined") {
    const $ = id => document.getElementById(id);
    let topics = [], session = null, runningId = null;
    const openTopics = new Set();
    const editor = $("editor");

    function clearFeedback() { $("feedback").textContent = ""; }
    function showFeedback(text) { $("feedback").textContent = text; }
    function showEditor() {
        const {topic, lesson} = session.current;
        const index = session.entries.findIndex(item => item.lesson.id === lesson.id);
        $("lesson-view").hidden = false;
        $("breadcrumb").textContent = topic.title;
        $("lesson-title").textContent = lesson.title;
        $("progress").textContent = "Lección " + (index + 1) + " de " + session.entries.length;
        $("description").textContent = lesson.description;
        $("expected").textContent = lesson.expected;
        $("challenge").textContent = lesson.challenge;
        $("prev").disabled = index === 0;
        $("next").disabled = index === session.entries.length - 1;
        editor.value = session.code();
        editor.scrollTop = 0;
        editor.scrollLeft = 0;
        updateEditor();
        renderOutput();
        clearFeedback();
        renderTopics();
    }

    function renderTopics() {
        const query = $("search").value.trim();
        const root = $("lessons");
        root.replaceChildren();
        for (const topic of topics) {
            const filtered = topic.lessons.filter(lesson => matches(topic, lesson, query));
            if (!filtered.length) continue;
            const details = document.createElement("details");
            details.className = "topic";
            details.open = !!query || openTopics.has(topic.id) || session.current.topic.id === topic.id;
            const summary = document.createElement("summary");
            summary.textContent = topic.title;
            const count = document.createElement("small");
            count.textContent = String(filtered.length);
            summary.append(count);
            details.append(summary);
            details.addEventListener("toggle", () => {
                if (!($("search").value.trim())) {
                    if (details.open) openTopics.add(topic.id);
                    else openTopics.delete(topic.id);
                }
            });
            for (const lesson of filtered) {
                const button = document.createElement("button");
                button.type = "button";
                button.textContent = lesson.title;
                if (session.current.lesson.id === lesson.id) button.setAttribute("aria-current", "true");
                button.addEventListener("click", () => select(lesson.id));
                details.append(button);
            }
            root.append(details);
        }
        if (!root.children.length) {
            const p = document.createElement("p");
            p.className = "muted";
            p.textContent = "No se encontraron lecciones.";
            root.append(p);
        }
    }

    function select(id) {
        session.select(id);
        openTopics.add(session.current.topic.id);
        showEditor();
        // El editor sigue disponible aunque se esté ejecutando otra lección.
    }

    function updateEditor() {
        const code = editor.value;
        const bytes = codeBytes(code);
        $("bytes").textContent = bytes + " / " + MAX_CODE + " bytes";
        $("line-numbers").textContent = Array.from({length: code.split("\n").length}, (_, index) => index + 1).join("\n");
        $("line-numbers").scrollTop = editor.scrollTop;
        $("run").disabled = runningId !== null || bytes > MAX_CODE || !code.trim();
        $("run").textContent = runningId === null ? "▶ Ejecutar" : "Ejecutando…";
        const url = playgroundUrl(code);
        $("playground").href = url;
        $("playground").title = new URL(url).searchParams.has("code") ? "Abrir el código actual en el servicio externo" : "Código largo: cópialo y pégalo en Rust Playground";
    }

    function renderOutput() {
        const id = session.current.lesson.id;
        const saved = session.results.get(id);
        const status = $("status");
        const message = $("console-message");
        let state = "", label = "Sin ejecutar", info = "Ejecuta el código para ver el resultado real.";
        let stdout = "", stderr = "";
        if (runningId === id) {
            state = "running"; label = "Compilando…"; info = "Esperando el resultado de Rust Playground.";
        } else if (saved) {
            if (saved.error) {
                state = "error"; label = "Error de servicio"; info = saved.error;
            } else {
                ({stdout, stderr} = saved.data);
                state = saved.data.success ? "ok" : "error";
                label = saved.data.success ? "Ejecutado" : "Error de código";
                info = stdout || stderr ? "" : "El programa terminó sin producir salida.";
            }
            if (saved.code !== editor.value) info = "Resultado del código anterior. Vuelve a ejecutar para actualizarlo." + (info ? " " + info : "");
        }
        status.dataset.state = state;
        status.textContent = label;
        message.textContent = info;
        message.hidden = !info;
        $("stdout-section").hidden = !stdout;
        $("stderr-section").hidden = !stderr;
        $("stdout").textContent = stdout;
        $("stderr").textContent = stderr;
    }

    async function execute() {
        if (!session || runningId !== null || $("run").disabled) return;
        const id = session.current.lesson.id, code = editor.value;
        runningId = id;
        updateEditor();
        renderOutput();
        clearFeedback();
        try {
            const data = await runRust(code);
            session.results.set(id, {code, data});
        } catch (error) {
            session.results.set(id, {code, error: error.message || "No se pudo conectar con el servidor."});
        } finally {
            runningId = null;
            updateEditor();
            renderOutput();
        }
    }

    async function load() {
        $("load-error").hidden = true;
        $("lesson-view").hidden = true;
        $("lessons").textContent = "Cargando ejemplos…";
        try {
            const response = await fetch("/laboratorio/lecciones.json");
            if (!response.ok) throw new Error("Temario no disponible");
            topics = await response.json();
            session = createSession(topics);
            if (!session.current) throw new Error("Temario vacío");
            $("topic-count").textContent = String(topics.length);
            $("lesson-count").textContent = String(session.entries.length);
            select(session.current.lesson.id);
        } catch {
            session = null;
            $("lessons").textContent = "Temario no disponible.";
            $("load-error").hidden = false;
        }
    }

    editor.addEventListener("input", () => {
        if (!session) return;
        session.edit(editor.value);
        updateEditor();
        renderOutput();
        clearFeedback();
    });
    editor.addEventListener("scroll", () => { $("line-numbers").scrollTop = editor.scrollTop; });
    editor.addEventListener("keydown", event => {
        if ((event.ctrlKey || event.metaKey) && event.key === "Enter") {
            event.preventDefault();
            execute();
        }
    });
    $("run").addEventListener("click", execute);
    $("reset").addEventListener("click", () => {
        if (!session) return;
        if (runningId === session.current.lesson.id) { showFeedback("Espera a que termine la ejecución para restaurar."); return; }
        session.reset(); showEditor(); showFeedback("Ejemplo original restaurado.");
    });
    $("copy").addEventListener("click", async () => {
        try {
            await navigator.clipboard.writeText(editor.value);
            showFeedback("Código copiado.");
        } catch {
            editor.focus(); editor.select();
            showFeedback("Código seleccionado. Usa Ctrl/Cmd + C.");
        }
    });
    $("search").addEventListener("input", () => { if (session) renderTopics(); });
    const move = offset => {
        const index = session.entries.findIndex(item => item.lesson.id === session.current.lesson.id);
        const entry = session.entries[index + offset];
        if (entry) {
            $("search").value = "";
            select(entry.lesson.id);
        }
    };
    $("prev").addEventListener("click", () => move(-1));
    $("next").addEventListener("click", () => move(1));
    $("retry").addEventListener("click", load);
    load();
}
