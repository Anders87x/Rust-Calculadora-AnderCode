"use strict";

const $ = id => document.getElementById(id);
const grid = $("pokemon-grid");
const dialog = $("detail-dialog");
const search = $("search");
const type = $("type");
const order = $("order");
const PAGE_SIZE = 25;
let items = [];
let page = 1;
let loading = false;
let listReady = false;
let listVersion = 0;
let detailVersion = 0;
let timer;
let listRequest;
let detailRequest;
let currentDetail = null;

const typeLabels = {
  normal: "Normal", fire: "Fuego", water: "Agua", electric: "Eléctrico", grass: "Planta",
  ice: "Hielo", fighting: "Lucha", poison: "Veneno", ground: "Tierra", flying: "Volador",
  psychic: "Psíquico", bug: "Bicho", rock: "Roca", ghost: "Fantasma", dragon: "Dragón",
  dark: "Siniestro", steel: "Acero", fairy: "Hada"
};
const typeColors = {
  normal: "#686d6a", fire: "#ad4a25", water: "#285fb0", electric: "#897113",
  grass: "#387b49", ice: "#357c85", fighting: "#a73838", poison: "#7f4394",
  ground: "#84673a", flying: "#6868a5", psychic: "#b43d6d", bug: "#657c25",
  rock: "#826929", ghost: "#65528b", dragon: "#594eb4", dark: "#564a42",
  steel: "#596b83", fairy: "#a34f86"
};
const statLabels = {
  hp: "PS", attack: "Ataque", defense: "Defensa", "special-attack": "At. especial",
  "special-defense": "Def. especial", speed: "Velocidad"
};

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}

const number = id => "#" + String(id).padStart(3, "0");
const displayName = name => name.split("-").map(word => word.charAt(0).toUpperCase() + word.slice(1)).join(" ");
const measure = value => Number(value).toLocaleString("es-PE", { maximumFractionDigits: 1 });

async function api(url, signal) {
  const response = await fetch(url, { signal, headers: { Accept: "application/json" } });
  if (!response.ok) {
    let message = "No se pudo obtener la información. Inténtalo de nuevo.";
    try {
      const payload = await response.json();
      if (typeof payload.error === "string") message = payload.error;
    } catch { /* El servidor puede devolver texto si la solicitud es inválida. */ }
    throw new Error(message);
  }
  return response.json();
}

function feedback(message, canRetry = false) {
  $("feedback").hidden = !message;
  $("feedback-text").textContent = message || "";
  $("retry").hidden = !canRetry;
}

function showLoading() {
  loading = true;
  listReady = false;
  grid.setAttribute("aria-busy", "true");
  $("pagination").hidden = true;
  $("result-count").textContent = "Consultando PokéAPI…";
  feedback("");
  grid.replaceChildren(...Array.from({ length: 10 }, () => {
    const skeleton = element("div", "skeleton");
    skeleton.setAttribute("aria-hidden", "true");
    return skeleton;
  }));
}

function refresh(delay = 0) {
  clearTimeout(timer);
  listRequest?.abort();
  const version = ++listVersion;
  page = 1;
  showLoading();
  timer = setTimeout(() => loadList(version), delay);
}

async function loadList(version) {
  const controller = new AbortController();
  listRequest = controller;
  const params = new URLSearchParams();
  if (search.value.trim()) params.set("q", search.value.trim());
  if (type.value) params.set("tipo", type.value);
  try {
    const result = await api("/api/pokemon?" + params.toString(), controller.signal);
    if (version !== listVersion) return;
    if (!Array.isArray(result)) throw new Error("Respuesta inesperada del servidor.");
    items = result;
    loading = false;
    listReady = true;
    renderList();
  } catch (error) {
    if (version !== listVersion || error.name === "AbortError") return;
    loading = false;
    items = [];
    grid.replaceChildren();
    grid.setAttribute("aria-busy", "false");
    $("result-count").textContent = "Catálogo no disponible";
    $("pagination").hidden = true;
    feedback(error.message || "No se pudo conectar con el servidor Rust.", true);
  }
}

function getImage(url, name, lazy = true) {
  const img = element("img");
  img.alt = displayName(name);
  if (lazy) img.loading = "lazy";
  img.decoding = "async";
  img.addEventListener("error", () => {
    img.replaceWith(element("span", "image-fallback", "Imagen no disponible"));
  }, { once: true });
  img.src = url;
  return img;
}

function card(pokemon) {
  const button = element("button", "pokemon-card");
  button.type = "button";
  button.setAttribute("aria-label", "Ver ficha de " + displayName(pokemon.name) + ", " + number(pokemon.id));
  const art = element("div", "card-art");
  art.append(element("span", "number", number(pokemon.id)), getImage(pokemon.image, pokemon.name));
  const info = element("div", "card-info");
  const arrow = element("span", "card-arrow", "↗");
  arrow.setAttribute("aria-hidden", "true");
  info.append(element("span", "card-name", displayName(pokemon.name)), arrow);
  button.append(art, info);
  button.addEventListener("click", () => openDetail(pokemon));
  return button;
}

function renderList() {
  if (loading || !listReady) return;
  grid.setAttribute("aria-busy", "false");
  feedback("");
  const sorted = [...items];
  if (order.value === "name") sorted.sort((a, b) => a.name.localeCompare(b.name));
  else if (order.value === "name-desc") sorted.sort((a, b) => b.name.localeCompare(a.name));
  else sorted.sort((a, b) => order.value === "number-desc" ? b.id - a.id : a.id - b.id);

  const pages = Math.max(1, Math.ceil(sorted.length / PAGE_SIZE));
  page = Math.min(Math.max(page, 1), pages);
  const start = (page - 1) * PAGE_SIZE;
  const visible = sorted.slice(start, start + PAGE_SIZE);
  grid.replaceChildren(...visible.map(card));
  if (!sorted.length) {
    $("result-count").textContent = "0 de 150 Pokémon";
    feedback("No encontramos Pokémon con esos filtros.");
  } else {
    $("result-count").textContent = sorted.length + " de 150 Pokémon · Mostrando " + (start + 1) + "–" + (start + visible.length);
  }
  $("pagination").hidden = pages <= 1;
  $("page-label").textContent = "Página " + page + " de " + pages;
  $("prev").disabled = page === 1;
  $("next").disabled = page >= pages;
}

function setPage(value) {
  page = value;
  renderList();
  $("catalog-title").scrollIntoView({ block: "start", behavior: "instant" });
}

function metric(label, value) {
  const box = element("div", "metric");
  box.append(element("span", "", label), element("strong", "", value));
  return box;
}

function showDetail(pokemon) {
  $("detail-title").textContent = displayName(pokemon.name) + " " + number(pokemon.id);
  const layout = element("div", "detail-layout");
  const left = element("div");
  const art = element("div", "detail-art");
  art.append(element("span", "number", number(pokemon.id)), getImage(pokemon.image, pokemon.name, false));
  const chips = element("div", "types");
  for (const kind of pokemon.types) {
    const chip = element("span", "type-chip", typeLabels[kind] || displayName(kind));
    chip.style.setProperty("--type-color", typeColors[kind] || "#596677");
    chips.append(chip);
  }
  const metrics = element("div", "metrics");
  metrics.append(
    metric("Altura", measure(pokemon.height_m) + " m"),
    metric("Peso", measure(pokemon.weight_kg) + " kg"),
    metric("Experiencia base", pokemon.base_experience ?? "—"),
    metric("Total de estadísticas", pokemon.stats.reduce((sum, stat) => sum + stat.base_stat, 0))
  );
  left.append(art, chips, metrics);

  const right = element("div");
  const stats = element("section", "stats");
  stats.append(element("h3", "", "Estadísticas base"));
  for (const entry of pokemon.stats) {
    const row = element("div", "stat");
    const track = element("div", "stat-track");
    const fill = element("div", "stat-fill");
    fill.style.width = Math.max(0, Math.min(100, entry.base_stat / 255 * 100)) + "%";
    track.setAttribute("aria-hidden", "true");
    track.append(fill);
    row.append(element("span", "stat-label", statLabels[entry.name] || displayName(entry.name)), track, element("span", "stat-value", entry.base_stat));
    stats.append(row);
  }
  const abilities = element("section", "abilities");
  abilities.append(element("h3", "", "Habilidades"));
  const list = element("div", "ability-list");
  for (const ability of pokemon.abilities) {
    const chip = element("span", "ability", displayName(ability.name));
    if (ability.is_hidden) chip.append(element("small", "", " · Oculta"));
    list.append(chip);
  }
  abilities.append(list);
  right.append(stats, abilities);
  layout.append(left, right);
  $("detail-content").replaceChildren(layout);
}

async function openDetail(pokemon) {
  detailRequest?.abort();
  const controller = new AbortController();
  detailRequest = controller;
  const version = ++detailVersion;
  currentDetail = pokemon;
  $("detail-title").textContent = displayName(pokemon.name) + " " + number(pokemon.id);
  $("detail-content").replaceChildren(element("div", "feedback", "Cargando ficha…"));
  if (!dialog.open) dialog.showModal();
  try {
    const data = await api("/api/pokemon/" + pokemon.id, controller.signal);
    if (version !== detailVersion || !dialog.open) return;
    showDetail(data);
  } catch (error) {
    if (error.name === "AbortError" || version !== detailVersion || !dialog.open) return;
    const block = element("div", "feedback");
    const retry = element("button", "button primary", "Reintentar");
    retry.type = "button";
    retry.addEventListener("click", () => currentDetail && openDetail(currentDetail));
    block.append(element("p", "", error.message || "No se pudo cargar la ficha."), retry);
    $("detail-content").replaceChildren(block);
  }
}

$("filters").addEventListener("submit", event => {
  event.preventDefault();
  refresh();
});
search.addEventListener("input", () => refresh(250));
type.addEventListener("change", () => refresh());
order.addEventListener("change", () => { page = 1; renderList(); });
$("clear").addEventListener("click", () => {
  search.value = ""; type.value = ""; order.value = "number"; refresh(); search.focus();
});
$("retry").addEventListener("click", () => refresh());
$("prev").addEventListener("click", () => setPage(page - 1));
$("next").addEventListener("click", () => setPage(page + 1));
$("close-dialog").addEventListener("click", () => dialog.close());
dialog.addEventListener("click", event => { if (event.target === dialog) dialog.close(); });
dialog.addEventListener("close", () => {
  ++detailVersion;
  detailRequest?.abort();
  currentDetail = null;
});

refresh();
