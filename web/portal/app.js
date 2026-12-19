"use strict";

const keypad = document.getElementById("keypad");
const demo = document.getElementById("demo");
const result = document.getElementById("result");
const expression = document.getElementById("expression");
const message = document.getElementById("calc-message");
const status = document.getElementById("server-status");

const MAX_KEYS = 256;
const VALID_KEYS = new Set(["0","1","2","3","4","5","6","7","8","9","C","DEL",".",",","±","%","+","-","−","*","×","/","÷","="]);
let keys = [];
let currentRequest = 0;
let controller;

function setStatus(online) {
  status.dataset.state = online ? "online" : "offline";
  status.textContent = online ? "Servidor activo" : "Sin conexión";
}

function render(data) {
  expression.textContent = data.expression || "";
  result.textContent = data.display;
  result.dataset.error = String(Boolean(data.error));
  result.dataset.small = String(data.display.length > 13);
  message.textContent = data.error || "";
}

// El navegador solo recopila las teclas. La matemática se realiza en Rust.
async function press(key) {
  if (!VALID_KEYS.has(key)) return;
  if (key === "C") {
    keys = [];
  } else {
    if (keys.length >= MAX_KEYS) {
      message.textContent = "Límite de la demo. Pulsa C para limpiar.";
      return;
    }
    keys.push(key);
  }

  const requestId = ++currentRequest;
  controller?.abort();
  controller = new AbortController();
  message.textContent = "";
  demo.setAttribute("aria-busy", "true");
  try {
    const response = await fetch("/api/calcular", {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ keys }),
      signal: controller.signal
    });
    if (requestId !== currentRequest) return;
    if (!response.ok) {
      message.textContent = "No se pudo procesar la operación. Pulsa C e inténtalo de nuevo.";
      return;
    }
    const data = await response.json();
    if (requestId !== currentRequest) return;
    render(data);
    setStatus(true);
  } catch (error) {
    if (error.name === "AbortError" || requestId !== currentRequest) return;
    setStatus(false);
    message.textContent = "No se pudo conectar con el servidor Rust.";
  } finally {
    if (requestId === currentRequest) demo.removeAttribute("aria-busy");
  }
}

keypad.addEventListener("click", event => {
  const button = event.target.closest("button[data-key]");
  if (button) press(button.dataset.key);
});

demo.addEventListener("keydown", event => {
  if (event.ctrlKey || event.metaKey || event.altKey) return;
  const equivalents = { Escape: "C", Delete: "C", Backspace: "DEL" };
  const key = equivalents[event.key] || event.key;
  if (VALID_KEYS.has(key)) {
    event.preventDefault();
    press(key);
  }
});

async function checkServer() {
  try {
    const response = await fetch("/api/proyecto", { cache: "no-store" });
    if (!response.ok) throw new Error("API no disponible");
    const info = await response.json();
    if (!currentRequest) setStatus(info.status === "online");
  } catch {
    if (!currentRequest) setStatus(false);
  }
}

checkServer();
