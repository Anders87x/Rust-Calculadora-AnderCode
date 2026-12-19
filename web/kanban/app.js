"use strict";
const $ = id => document.getElementById(id);
const board = $("board"), taskDialog = $("task-dialog"), deleteDialog = $("delete-dialog");
const statuses = {todo:"Pendiente",doing:"En progreso",done:"Completado"};
const priorities = {high:"Alta",medium:"Media",low:"Baja"};
const state = {tasks:[],busy:false,loaded:false,dragId:null,deleteId:null};
const apiBase = "/api/kanban/tareas";

function element(tag, className, text) {
  const node = document.createElement(tag);
  if (className) node.className = className;
  if (text !== undefined) node.textContent = text;
  return node;
}
async function api(path = "", options = {}) {
  const response = await fetch(apiBase + path, {
    method: options.method || "GET", cache:"no-store",
    ...(options.body === undefined ? {} : {
      headers:{"Content-Type":"application/json"}, body:JSON.stringify(options.body),
    }),
  });
  if (!response.ok) {
    const error = await response.json().catch(() => null);
    throw new Error(error?.error || "No se pudo completar la solicitud (" + response.status + ").");
  }
  return response.status === 204 ? null : response.json();
}
function notice(text = "", error = false) {
  const box = $("notice");
  box.textContent = text; box.hidden = !text; box.dataset.error = String(error);
}
function storageStatus(online) {
  const label = $("storage-status");
  label.dataset.state = online ? "online" : "offline";
  label.replaceChildren(element("span","status-dot"), document.createTextNode(online ? " SQLite conectado" : " No se pudo conectar con SQLite"));
}
function setBusy(busy) {
  state.busy = busy; board.setAttribute("aria-busy",String(busy));
  for (const id of ["new-task","refresh","save-task","confirm-delete"]) $(id).disabled = busy;
  for (const node of document.querySelectorAll(".new-column, .task-card button, .task-card select, .close-dialog, .close-delete, .empty button")) node.disabled = busy;
  $("save-task").textContent = busy && taskDialog.open ? "Guardando…" : "Guardar tarea";
  $("confirm-delete").textContent = busy && deleteDialog.open ? "Eliminando…" : "Eliminar";
}
function matchesFilter(task) {
  const query = $("search").value.trim().toLocaleLowerCase("es");
  const priority = $("priority-filter").value;
  const text = (task.title + " " + task.description).toLocaleLowerCase("es");
  return (!query || text.includes(query)) && (priority === "all" || task.priority === priority);
}
function dateLabel(value) {
  const date = new Date(value);
  return Number.isNaN(date.getTime()) ? "Sin fecha" :
    new Intl.DateTimeFormat("es-PE",{day:"2-digit",month:"short",year:"numeric"}).format(date);
}
function button(label, className, action, ariaLabel) {
  const node = element("button",className,label);
  node.type = "button"; node.setAttribute("aria-label",ariaLabel || label); node.disabled = state.busy;
  node.addEventListener("click",action); return node;
}
function taskCard(task) {
  const card = element("article","task-card");
  card.draggable = !state.busy; card.dataset.taskId = String(task.id);
  const top = element("div","task-top"), actions = element("div","card-actions");
  actions.append(
    button("Editar","edit",() => openTask(task),"Editar " + task.title),
    button("Eliminar","delete",() => openDelete(task),"Eliminar " + task.title),
  );
  top.append(element("span","priority " + task.priority,priorities[task.priority] || task.priority),actions);
  card.append(top,element("h4","",task.title));
  if (task.description) card.append(element("p","task-description",task.description));
  const footer = element("div","task-footer"), date = element("time","",dateLabel(task.updated_at));
  date.dateTime = task.updated_at; date.title = "Última actualización";
  const select = element("select","move-select");
  select.setAttribute("aria-label","Cambiar estado de " + task.title);
  for (const [value,label] of Object.entries(statuses)) {
    const option = element("option","",label);
    option.value = value; option.selected = value === task.status; select.append(option);
  }
  select.disabled = state.busy;
  select.addEventListener("change",() => moveTask(task.id,select.value));
  footer.append(date,select); card.append(footer);
  card.addEventListener("dragstart",event => {
    if (state.busy || event.target !== card) {event.preventDefault(); return;}
    state.dragId = task.id; event.dataTransfer.effectAllowed = "move";
    event.dataTransfer.setData("text/plain",String(task.id)); card.classList.add("dragging");
  });
  card.addEventListener("dragend",() => {
    state.dragId = null; card.classList.remove("dragging"); clearDropStyles();
  });
  return card;
}
function render() {
  const filtered = state.tasks.filter(matchesFilter);
  $("total-count").textContent = state.tasks.length;
  for (const status of Object.keys(statuses)) {
    $(status + "-count").textContent = state.tasks.filter(task => task.status === status).length;
    const visible = filtered.filter(task => task.status === status);
    document.querySelector('[data-count="' + status + '"]').textContent = visible.length;
    const list = document.querySelector('[data-list="' + status + '"]');
    list.replaceChildren();
    for (const task of visible) list.append(taskCard(task));
    if (!visible.length) {
      const empty = element("div","empty");
      if (!state.loaded) {
        empty.append(element("span","",state.busy ? "Cargando tareas…" : "Tablero no disponible"));
      } else if (state.tasks.some(task => task.status === status)) {
        empty.append(element("span","","No hay coincidencias."));
      } else {
        empty.append(element("span","","Aún no hay tareas."));
        empty.append(button("＋ Crear tarea","",() => openTask(null,status),"Crear tarea en " + statuses[status]));
      }
      list.append(empty);
    }
  }
  $("visible-count").textContent = filtered.length + (filtered.length === 1 ? " tarea" : " tareas");
}
function upsert(task) {
  state.tasks = state.tasks.filter(item => item.id !== task.id);
  state.tasks.push(task);
  state.tasks.sort((a,b) => b.updated_at.localeCompare(a.updated_at) || b.id - a.id);
}
async function loadTasks() {
  if (state.busy) return;
  setBusy(true); notice(); render();
  try {
    state.tasks = await api(); state.loaded = true; storageStatus(true);
  } catch (error) {
    storageStatus(false); notice(error.message,true);
  } finally {
    setBusy(false); render();
  }
}
function openTask(task = null, status = "todo") {
  if (state.busy) return;
  $("task-form").reset();
  $("task-id").value = task?.id ?? "";
  $("dialog-title").textContent = task ? "Editar tarea" : "Nueva tarea";
  $("dialog-subtitle").textContent = task ? "Actualiza los datos de esta tarea." : "Completa la información de tu tarea.";
  $("task-title").value = task?.title ?? "";
  $("task-description").value = task?.description ?? "";
  $("task-priority").value = task?.priority ?? "medium";
  $("task-status").value = task?.status ?? status;
  $("form-error").textContent = "";
  taskDialog.showModal(); $("task-title").focus();
}
$("task-form").addEventListener("submit",async event => {
  event.preventDefault(); if (state.busy) return;
  const title = $("task-title").value.trim();
  if (!title) { $("form-error").textContent = "Escribe un título para la tarea."; $("task-title").focus(); return; }
  const id = $("task-id").value;
  const body = {title,description:$("task-description").value.trim(),priority:$("task-priority").value,status:$("task-status").value};
  setBusy(true); $("form-error").textContent = "";
  try {
    const task = await api(id ? "/" + id : "",{method:id ? "PUT" : "POST",body});
    upsert(task); state.loaded = true; storageStatus(true);
    taskDialog.close(); notice(id ? "Tarea actualizada." : "Tarea creada.");
  } catch (error) {
    $("form-error").textContent = error.message;
  } finally {setBusy(false); render();}
});
function openDelete(task) {
  if (state.busy) return;
  state.deleteId = task.id; $("delete-name").textContent = task.title; $("delete-error").textContent = "";
  deleteDialog.showModal();
}
$("delete-form").addEventListener("submit",async event => {
  event.preventDefault(); if (state.busy || state.deleteId === null) return;
  const id = state.deleteId;
  setBusy(true); $("delete-error").textContent = "";
  try {
    await api("/" + id,{method:"DELETE"});
    state.tasks = state.tasks.filter(task => task.id !== id); storageStatus(true);
    deleteDialog.close(); state.deleteId = null; notice("Tarea eliminada.");
  } catch (error) {
    $("delete-error").textContent = error.message;
  } finally {setBusy(false); render();}
});
async function moveTask(id,status) {
  if (state.busy) return;
  const task = state.tasks.find(item => item.id === id);
  if (!task || !Object.hasOwn(statuses,status) || task.status === status) return;
  setBusy(true);
  try {
    const updated = await api("/" + id + "/estado",{method:"PATCH",body:{status}});
    upsert(updated); storageStatus(true); notice("Tarea movida a " + statuses[status] + ".");
  } catch (error) {
    notice(error.message,true);
  } finally {setBusy(false); render();}
}
function clearDropStyles() {
  for (const column of document.querySelectorAll(".column")) column.classList.remove("drag-over");
}
for (const column of document.querySelectorAll(".column")) {
  column.addEventListener("dragover",event => {
    if (state.dragId === null || state.busy) return;
    event.preventDefault(); event.dataTransfer.dropEffect = "move"; column.classList.add("drag-over");
  });
  column.addEventListener("dragleave",event => {
    if (!event.relatedTarget || !column.contains(event.relatedTarget)) column.classList.remove("drag-over");
  });
  column.addEventListener("drop",event => {
    if (state.dragId === null || state.busy) return;
    event.preventDefault(); const id = state.dragId; state.dragId = null; clearDropStyles();
    moveTask(id,column.dataset.status);
  });
}
for (const node of document.querySelectorAll(".new-column")) node.addEventListener("click",() => openTask(null,node.dataset.new));
for (const node of document.querySelectorAll(".close-dialog")) node.addEventListener("click",() => {if (!state.busy) taskDialog.close();});
for (const node of document.querySelectorAll(".close-delete")) node.addEventListener("click",() => {if (!state.busy) deleteDialog.close();});
for (const dialog of [taskDialog,deleteDialog]) dialog.addEventListener("cancel",event => {if (state.busy) event.preventDefault();});
$("new-task").addEventListener("click",() => openTask());
$("refresh").addEventListener("click",loadTasks);
$("search").addEventListener("input",render);
$("priority-filter").addEventListener("change",render);
loadTasks();
