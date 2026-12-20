"use strict";
const MODEL = "qwen3:4b";
const MAX_PROMPT_BYTES = 4096;
const MAX_MESSAGE_BYTES = 6144;
const MAX_HISTORY_BYTES = 12288;
const MAX_BODY_BYTES = 16384;
const encoder = new TextEncoder();
const byteLength = value => encoder.encode(value).length;

function buildHistory(previous, prompt) {
    const content = prompt.trim();
    if (!content || byteLength(content) > MAX_PROMPT_BYTES) throw new Error("Escribe un mensaje de 1 a 4096 bytes.");
    let messages = [{role:"user", content}];
    // Mantiene hasta cinco pares consecutivos, sin separar pregunta y respuesta.
    for (let end = previous.length; end >= 2 && messages.length < 11; end -= 2) {
        const pair = previous.slice(end - 2, end).map(({role, content}) => ({role, content}));
        if (pair[0].role !== "user" || pair[1].role !== "assistant" || pair.some(m => !m.content.trim() || byteLength(m.content) > MAX_MESSAGE_BYTES)) break;
        const candidate = [...pair, ...messages];
        if (candidate.reduce((sum,m) => sum + byteLength(m.content),0) > MAX_HISTORY_BYTES ||
            byteLength(JSON.stringify({messages:candidate})) > MAX_BODY_BYTES) break;
        messages = candidate;
    }
    if (byteLength(JSON.stringify({messages})) > MAX_BODY_BYTES) throw new Error("Reduce el tamaño de tu mensaje.");
    return messages;
}

async function readResponse(response) {
    const data = await response.json().catch(() => null);
    if (!response.ok) throw new Error(typeof data?.error === "string" ? data.error : "No se pudo completar la solicitud a Rust.");
    return data;
}

async function fetchStatus(fetcher = fetch) {
    const data = await readResponse(await fetcher("/api/ollama/estado", {cache:"no-store"}));
    if (data?.online !== true || data?.model !== MODEL || typeof data.model_available !== "boolean") throw new Error("Respuesta de estado no válida.");
    return data;
}

async function fetchConfiguration(fetcher = fetch) {
    const data = await readResponse(await fetcher("/api/ollama/configuracion", {cache:"no-store"}));
    if (data?.model !== MODEL || typeof data.system_prompt !== "string" || !data.system_prompt.trim() ||
        typeof data.user_suffix !== "string" || typeof data.stream !== "boolean" || typeof data.think !== "boolean" ||
        typeof data.keep_alive !== "string" || !data.options || typeof data.options !== "object" ||
        !Number.isFinite(data.options.temperature) || !Number.isInteger(data.options.num_ctx) ||
        !Number.isInteger(data.options.num_predict) || !data.format || typeof data.format !== "object") {
        throw new Error("No se pudo leer la configuración del chat.");
    }
    return data;
}

function displayOptions(config) {
    const {model, stream, think, keep_alive, options, format} = config;
    return JSON.stringify({model, stream, think, keep_alive, options, format}, null, 2);
}

async function sendChat(messages, fetcher = fetch) {
    const data = await readResponse(await fetcher("/api/ollama/chat", {
        method:"POST", headers:{"Content-Type":"application/json"}, body:JSON.stringify({messages})
    }));
    if (data?.model !== MODEL || typeof data.reply !== "string" || !data.reply.trim() || typeof data.duration_ms !== "number") throw new Error("Ollama no devolvió una respuesta válida.");
    return data;
}

if (typeof module !== "undefined" && module.exports) module.exports = {MODEL, byteLength, buildHistory, fetchStatus, fetchConfiguration, displayOptions, sendChat};

if (typeof document !== "undefined") {
    const $ = id => document.getElementById(id);
    const prompt = $("prompt"), messages = $("messages");
    let history = [], pending = false, ready = false, checking = false;
    let config = null, loadingConfig = false;

    async function loadConfig() {
        if (loadingConfig) return;
        loadingConfig = true;
        $("retry-config").hidden = true;
        $("copy-system-prompt").disabled = true;
        $("config-feedback").textContent = "Cargando configuración desde Rust…";
        try {
            config = await fetchConfiguration();
            $("system-prompt").textContent = config.system_prompt;
            $("model-options").textContent = displayOptions(config);
            $("user-suffix").textContent = "Sufijo que Rust añade a la última pregunta: " + JSON.stringify(config.user_suffix);
            $("config-feedback").textContent = "";
            $("copy-system-prompt").disabled = false;
        } catch (error) {
            config = null;
            $("system-prompt").textContent = "Prompt no disponible.";
            $("model-options").textContent = "Parámetros no disponibles.";
            $("user-suffix").textContent = "";
            $("config-feedback").textContent = error.message || "No se pudo consultar la configuración de Rust.";
            $("retry-config").hidden = false;
        } finally { loadingConfig = false; }
    }

    $("system-config").addEventListener("toggle", () => {
        if ($("system-config").open && !config) loadConfig();
    });
    $("retry-config").addEventListener("click", loadConfig);
    $("copy-system-prompt").addEventListener("click", async () => {
        if (!config) return;
        try {
            await navigator.clipboard.writeText(config.system_prompt);
            $("config-feedback").textContent = "Prompt copiado.";
        } catch {
            $("config-feedback").textContent = "No se pudo copiar automáticamente. Puedes seleccionar el texto del prompt.";
        }
    });

    function updateControls() {
        const size = byteLength(prompt.value);
        $("char-count").textContent = size + " / " + MAX_PROMPT_BYTES + " bytes";
        $("send").disabled = pending || !ready || !prompt.value.trim() || size > MAX_PROMPT_BYTES;
        $("new-chat").disabled = pending;
        $("check").disabled = checking || pending;
        prompt.disabled = pending;
    }

    function connection(state, label, detail) {
        $("status-dot").dataset.state = state;
        $("connection-status").textContent = label;
        $("connection-detail").textContent = detail;
    }

    function showError(message) {
        $("error").textContent = message;
        $("error").hidden = !message;
    }

    async function check() {
        if (checking || pending) return;
        checking = true;
        ready = false;
        connection("checking", "Comprobando…", "Buscando Ollama en tu equipo.");
        updateControls();
        try {
            const status = await fetchStatus();
            ready = status.model_available;
            if (ready) connection("online", "Listo para conversar", "Ollama conectado y qwen3:4b disponible.");
            else connection("missing", "Modelo no disponible", "Ejecuta ollama pull qwen3:4b y comprueba otra vez.");
        } catch (error) {
            connection("offline", "No disponible", error.message || "Comprueba que el servidor Rust y Ollama estén iniciados.");
        } finally {
            checking = false;
            updateControls();
        }
    }

    function scrollBottom() {
        const view = $("chat-scroll");
        view.scrollTop = view.scrollHeight;
    }

    async function copy(text) {
        try { await navigator.clipboard.writeText(text); $("feedback").textContent = "Respuesta copiada."; }
        catch { $("feedback").textContent = "No se pudo copiar automáticamente. Selecciona el texto para copiarlo."; }
    }

    function appendTurn(entry) {
        const turn = document.createElement("article");
        turn.className = "turn " + entry.role;
        if (entry.role === "assistant") {
            const avatar = document.createElement("span");
            avatar.className = "avatar"; avatar.textContent = "Q"; avatar.setAttribute("aria-hidden","true");
            turn.append(avatar);
        }
        const content = document.createElement("div");
        content.className = "turn-content";
        const label = document.createElement("span");
        label.className = "turn-label"; label.textContent = entry.role === "user" ? "Tú" : "Qwen3";
        const bubble = document.createElement("div");
        bubble.className = "bubble"; bubble.textContent = entry.content;
        content.append(label,bubble);
        if (entry.role === "assistant") {
            const footer = document.createElement("div");
            footer.className = "message-footer";
            const details = document.createElement("span");
            details.textContent = (entry.duration_ms/1000).toFixed(1) + " s" + (Number.isInteger(entry.tokens) ? " · " + entry.tokens + " tokens" : "") + (entry.truncated ? " · Límite de respuesta alcanzado" : "");
            const button = document.createElement("button");
            button.type = "button"; button.className = "copy-message"; button.textContent = "Copiar";
            button.addEventListener("click", () => copy(entry.content));
            footer.append(details,button); content.append(footer);
        }
        turn.append(content);
        messages.append(turn);
        $("empty").hidden = true;
        return turn;
    }

    async function submit() {
        if (pending || !ready || $("send").disabled) return;
        const draft = prompt.value;
        let request;
        try { request = buildHistory(history,draft); }
        catch(error){ showError(error.message); return; }
        const entry = request.at(-1);
        const optimistic = appendTurn(entry);
        pending = true; prompt.value = ""; showError(""); $("feedback").textContent = "";
        $("waiting").hidden = false; updateControls(); scrollBottom();
        try {
            const reply = await sendChat(request);
            const assistant = {role:"assistant",content:reply.reply,duration_ms:reply.duration_ms,tokens:reply.tokens,truncated:reply.truncated};
            history.push(entry,assistant);
            appendTurn(assistant);
        } catch (error) {
            optimistic.remove();
            prompt.value = draft;
            $("empty").hidden = history.length > 0;
            showError(error.message || "No se pudo obtener la respuesta. Inténtalo nuevamente.");
        } finally {
            pending = false; $("waiting").hidden = true; updateControls(); scrollBottom(); prompt.focus();
        }
    }

    $("chat-form").addEventListener("submit", event => {event.preventDefault(); submit();});
    prompt.addEventListener("input", updateControls);
    prompt.addEventListener("keydown", event => {
        if (event.key === "Enter" && !event.shiftKey && !event.isComposing) {event.preventDefault(); submit();}
    });
    $("check").addEventListener("click",check);
    $("new-chat").addEventListener("click", () => {
        if (pending) return;
        history = []; messages.replaceChildren(); $("empty").hidden = false; prompt.value = "";
        showError(""); $("feedback").textContent = ""; updateControls(); prompt.focus();
    });
    for (const button of document.querySelectorAll("[data-prompt]")) {
        button.addEventListener("click", () => {
            if (pending) return;
            prompt.value = button.dataset.prompt; updateControls(); prompt.focus();
        });
    }
    updateControls(); check();
}
