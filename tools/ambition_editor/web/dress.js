// Dress a room: select, move, add and delete props and cards over the room's
// picture. Every edit is a `dress` operation (scripts/regen/dress.sh, the one
// agents use): the server writes each to its owner (the world, the room's
// recipe, the overrides its generator keeps) and reports what changed.
"use strict";
(() => {
  const $ = id => document.getElementById(id);
  const esc = s => String(s ?? "").replace(/[&<>"']/g, c => ({"&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;", "'": "&#39;"})[c]);
  const SVG = "http://www.w3.org/2000/svg";
  const CUES = new Set(["LoadingZone", "EdgeExit", "NpcSpawn", "ChestSpawn", "Switch", "PickupSpawn", "GroundItem",
    "ShrineSpawn", "LockWall", "BossSpawn", "EnemySpawn", "PlayerStart"]);
  const [world, room] = (new URLSearchParams(location.search).get("room") || "").split("/");
  let model = null, selected = null, adding = null, pending = [];

  const status = (text, err) => { $("status").textContent = text; $("status").className = err ? "err" : ""; };
  const layerOn = name => document.querySelector(`[data-layer="${name}"]`).checked;

  async function load() {
    if (!world || !room) return status("Open this page from a room: dress.html?room=<world>/<room>", true);
    // The first load asks the server to parse the world and measure the art now,
    // so the first drag does not wait for them.
    const res = await fetch(`/api/room-model?world=${encodeURIComponent(world)}&room=${encodeURIComponent(room)}${model ? "" : "&warm=1"}`, {cache: "no-store"});
    const doc = await res.json();
    if (!res.ok) return status(`Room unavailable: ${doc.error || res.status}`, true);
    model = doc;
    $("scene-link").href = `scene.html?room=${encodeURIComponent(world + "/" + room)}`; $("scene-link").hidden = false;
    $("play").textContent = `./run_game.sh hot release -- --start-room ${room}`;
    const owner = doc.owner.status === "generated" ? `made by ${doc.owner.generator}; edits become overrides it keeps`
      : doc.owner.status === "HAND-EDITED" ? `made by ${doc.owner.generator}, edited in LDtk since: regeneration is blocked until \`level overrides capture ${room}\``
      : `authored in LDtk (${doc.owner.status})`;
    $("room-title").textContent = `${room} · ${world} · ${doc.size.join("×")} · ${owner}`;
    $("overrides").textContent = doc.overrides.length ? doc.overrides.map(op => JSON.stringify(op)).join("\n") : "(none)";
    const legend = (doc.layers.collision.find(g => g.layer === "Collision") || {values: {}}).values;
    $("paint-value").innerHTML = '<option value="0">0 · erase</option>' + Object.entries(legend)
      .map(([v, name]) => `<option value="${esc(v)}">${esc(v)} · ${esc(name)}</option>`).join("");
    $("prop-kinds").innerHTML = [...new Set(doc.layers.entities.filter(e => e.kind === "Prop").map(e => e.fields.kind).filter(Boolean))]
      .sort().map(k => `<option value="${esc(k)}">`).join("");
    draw();
    status(`${doc.layers.entities.length} entities, ${doc.layers.cards.length} cards. Drag to move; ${$("apply-on-drop").checked ? "each edit applies at once" : "edits wait in Pending"}.`);
  }

  function draw() {
    const [W, H] = model.size, stage = $("stage"), svg = $("overlay"), img = $("picture");
    const zoom = $("zoom").value === "fit" ? Math.min(1, (stage.parentElement.clientWidth - 2) / W) : Number($("zoom").value);
    stage.style.width = `${W * zoom}px`; stage.style.height = `${H * zoom}px`;
    svg.setAttribute("viewBox", `0 0 ${W} ${H}`);
    img.hidden = !(model.picture_url && layerOn("picture"));
    if (model.picture_url) img.src = model.picture_url;
    const parts = [];
    if (layerOn("cells")) {
      for (const grid of model.layers.collision.filter(g => g.layer === "Collision")) {
        const [cw] = grid.cells, g = grid.grid;
        grid.csv.forEach((v, i) => { if (v) parts.push(`<rect class="cell" x="${(i % cw) * g}" y="${Math.floor(i / cw) * g}" width="${g}" height="${g}"/>`); });
      }
    }
    if (layerOn("cards")) {
      // Far to near: the card on top under the pointer is the nearest, as it looks.
      const depth = c => Number(c.fields.depth ?? c.fields.z ?? 0);
      for (const c of [...model.layers.cards].sort((a, b) => depth(a) - depth(b))) {
        const id = String(c.fields.id || c.iid);
        parts.push(`<rect class="card${selected?.key === "card:" + id ? " sel" : ""}" data-key="card:${esc(id)}" x="${c.px[0]}" y="${c.px[1]}" width="${c.size[0]}" height="${c.size[1]}"><title>${esc(id)} · ${esc(c.fields.kind)} · depth ${esc(c.fields.depth ?? c.fields.z ?? "")}</title></rect>`);
      }
    }
    if (layerOn("entities")) {
      for (const e of model.layers.entities) {
        if (e.kind === "CameraZone") continue;
        const name = e.fields.name || e.fields.kind || e.fields.id || "";
        parts.push(`<rect class="ent${CUES.has(e.kind) ? " cue" : ""}${selected?.key === "ent:" + e.iid ? " sel" : ""}" data-key="ent:${esc(e.iid)}" x="${e.px[0]}" y="${e.px[1]}" width="${e.size[0]}" height="${e.size[1]}"><title>${esc(e.kind)} ${esc(e.iid)} ${esc(name)}</title></rect>`);
        parts.push(`<text x="${e.px[0] + 2}" y="${e.px[1] + 11}">${esc(e.kind === "Prop" ? name : e.kind)}</text>`);
      }
    }
    if (layerOn("labels")) {
      for (const l of model.layers.labels) parts.push(`<rect class="label" x="${l.px[0]}" y="${l.px[1]}" width="${l.size[0]}" height="${l.size[1]}"/><text x="${l.px[0] + 2}" y="${l.px[1] + 11}">${esc(l.fields.text || l.fields.name || "")}</text>`);
    }
    svg.innerHTML = parts.join("");
    stage.classList.toggle("adding", !!adding);
  }

  function find(key) {
    if (!key) return null;
    const [kind, id] = [key.slice(0, key.indexOf(":")), key.slice(key.indexOf(":") + 1)];
    if (kind === "ent") return {key, kind, item: model.layers.entities.find(e => e.iid === id)};
    return {key, kind, item: model.layers.cards.find(c => String(c.fields.id || c.iid) === id), id};
  }

  function showSelected() {
    const el = $("selected");
    if (!selected?.item) { el.innerHTML = '<p class="muted">Click a prop, entity or card.</p>'; return; }
    const it = selected.item;
    if (selected.kind === "ent") {
      el.innerHTML = `<p><b>${esc(it.kind)}</b> <code>${esc(it.iid)}</code><br>at ${esc(it.px.join(", "))} · ${esc(it.size.join("×"))} · layer ${esc(it.layer)}</p>
        <label>Fields (JSON)<textarea id="sel-fields" rows="5" spellcheck="false">${esc(JSON.stringify(it.fields, null, 1))}</textarea></label>
        <button id="set-fields">Set fields</button> <button id="delete">Delete</button>`;
      $("set-fields").onclick = () => {
        let fields; try { fields = JSON.parse($("sel-fields").value); } catch (e) { return status(`Fields are not JSON: ${e.message}`, true); }
        const changed = Object.fromEntries(Object.entries(fields).filter(([k, v]) => JSON.stringify(it.fields[k]) !== JSON.stringify(v)));
        const dropped = Object.keys(it.fields).filter((k) => !(k in fields));
        if (dropped.length) return status(`A field stays on its entity: put ${dropped.join(", ")} back, and set it to null to clear it.`, true);
        if (Object.keys(changed).length) queue({op: "set_prop", iid: it.iid, fields: changed});
      };
    } else {
      el.innerHTML = `<p><b>Card</b> <code>${esc(selected.id)}</code> · ${esc(it.fields.kind)}<br>at ${esc(it.px.join(", "))} · ${esc(it.size.join("×"))}</p>
        <div class="fields"><label>Depth step <input id="dz" type="number" value="100"></label></div>
        <button id="deeper">Deeper</button> <button id="nearer">Nearer</button> <button id="delete">Delete</button>
        <p class="muted">A card belongs to its room's Scene Composer recipe; an edit re-dresses every room the recipe dresses.</p>`;
      const base = String(selected.id).split("@")[0];
      $("deeper").onclick = () => queue({op: "move_card", id: base, dz: -Number($("dz").value)});
      $("nearer").onclick = () => queue({op: "move_card", id: base, dz: Number($("dz").value)});
    }
    $("delete").onclick = remove;
  }

  function remove() {
    if (!selected?.item) return;
    // A card goes from this room only (its row's exclude_ids); its recipe dresses other rooms.
    queue(selected.kind === "ent" ? {op: "remove_prop", iid: selected.item.iid} : {op: "hide_card", id: String(selected.id).split("@")[0]});
  }

  function queue(op) {
    pending.push(op);
    $("ops").value = JSON.stringify(pending, null, 1);
    $("pending-count").textContent = `(${pending.length})`;
    if ($("apply-on-drop").checked) run("apply");
  }

  // One request at a time: edits made while a save is in flight wait in
  // `pending` and go in the next one, so none is sent twice or lost.
  let busy = false;
  async function run(action) {
    if (busy) { if (action === "apply") return; return status("Busy with the last edit.", true); }
    let ops = [];
    if (action !== "undo") {
      try { ops = JSON.parse($("ops").value || "[]"); } catch (e) { return status(`Pending edits are not JSON: ${e.message}`, true); }
      if (!ops.length) return status("No pending edits.", true);
    }
    busy = true;
    const sent = ops.length;
    status(action === "undo" ? "Undoing…" : action === "apply" ? "Saving…" : "Previewing (pictures and checks)…");
    try {
      const res = await fetch("/api/dress", {method: "POST", headers: {"Content-Type": "application/json"},
        body: JSON.stringify({action, room, ops, capture: action === "apply" && $("capture").checked})});
      const doc = await res.json();
      if (!res.ok) { status(`${action} failed: ${doc.error || res.status}`, true); return; }
      if (action !== "preview") {
        pending = pending.slice(sent);  // what was queued during the save stays
        $("ops").value = pending.length ? JSON.stringify(pending, null, 1) : "";
        $("pending-count").textContent = pending.length ? `(${pending.length})` : "";
        await load(); selected = find(selected?.key); showSelected(); draw();
      }
      report(action, doc);  // last, so the result stays in the status line
    } finally {
      busy = false;
    }
    if (action === "apply" && pending.length && $("apply-on-drop").checked) run("apply");
  }

  function report(action, doc) {
    const el = $("report");
    if (action === "undo") { el.innerHTML = `<p>${esc(doc.message)}</p>`; return; }
    const covered = (doc.cue_check?.after || []).filter(c => c.covered);
    const before = new Set((doc.cue_check?.before || []).map(c => c.cue));
    el.innerHTML = `<p><b>${doc.applied ? `Applied revision ${esc(doc.revision)}` : "Preview: nothing written"}</b></p>
      <ul>${(doc.edits || []).map(l => `<li>${esc(l)}</li>`).join("")}</ul>
      <p>Files:</p><ul>${(doc.files || []).map(f => `<li><code>${esc(f.file)}</code> — ${esc(f.why)}</li>`).join("") || "<li>none</li>"}</ul>
      <p>Cues covered by foreground cards: ${covered.length} (${covered.filter(c => !before.has(c.cue)).length} new)</p>
      ${(doc.edge_check || []).map(e => `<p>Edges: ${esc(e.card)} (${esc(e.kind)}): ${esc(e.verdict)}</p>`).join("")}
      ${(doc.footing || []).map(f => `<p${f.in_the_air ? ' class="err"' : ""}>Footing: ${esc(f.kind)} ${esc(f.entity)} stands on ${esc(f.stands_on)}${f.in_the_air ? " — in the air" : ""}</p>`).join("")}
      <p><a href="${esc(doc.pictures?.before)}" target="_blank">before</a> · <a href="${esc(doc.pictures?.after)}" target="_blank">after</a>
      ${doc.game_picture?.ok ? ` · <a href="/${esc(doc.game_picture.picture.replace(/^.*?\/(\.agent\/)/, "$1"))}" target="_blank">in the game</a>` : ""}</p>`;
    status(doc.applied ? `Saved${doc.seconds != null ? ` in ${doc.seconds.toFixed(2)} s` : ""} (revision ${doc.revision}).` : "Preview ready.");
  }

  // -- pointer: select, drag to move, click to add ---------------------------------------------
  const svg = $("overlay");
  const toRoom = event => { const p = svg.createSVGPoint(); p.x = event.clientX; p.y = event.clientY; return p.matrixTransform(svg.getScreenCTM().inverse()); };
  let drag = null;
  let painting = null;
  svg.addEventListener("pointerdown", event => {
    const at = toRoom(event);
    if (adding === "paint") { painting = {start: at}; svg.setPointerCapture(event.pointerId); return; }
    if (adding) {
      const x = Math.round(at.x), y = Math.round(at.y);
      if (adding === "prop") {
        const kind = $("add-kind").value.trim(); if (!kind) return status("Name the prop kind first.", true);
        queue({op: "add_prop", entity: {type: "Prop", px: [x, y], size: [Number($("add-w").value), Number($("add-h").value)], fields: {kind, name: kind}}});
      } else {
        const id = $("card-id").value.trim(), target = $("card-target").value.trim();
        if (!id || !target) return status("A card needs an id and a target.", true);
        queue({op: "add_card", id, target, room_px: [x, y], z: Number($("card-z").value)});
      }
      adding = null; draw(); return;
    }
    const key = event.target.dataset?.key;
    selected = find(key); showSelected(); draw();
    if (!selected?.item) return;
    drag = {start: at, px: [...selected.item.px], moved: false};
    svg.setPointerCapture(event.pointerId);
  });
  svg.addEventListener("pointermove", event => {
    if (!drag) return;
    const at = toRoom(event), dx = Math.round(at.x - drag.start.x), dy = Math.round(at.y - drag.start.y);
    if (Math.abs(dx) + Math.abs(dy) < 2 && !drag.moved) return;
    drag.moved = true; drag.dx = dx; drag.dy = dy;
    const rect = svg.querySelector(`[data-key="${CSS.escape(selected.key)}"]`);
    if (rect) { rect.setAttribute("x", drag.px[0] + dx); rect.setAttribute("y", drag.px[1] + dy); }
  });
  svg.addEventListener("pointerup", event => {
    if (painting) {
      const end = toRoom(event), g = (model.layers.collision.find(l => l.layer === "Collision") || {grid: 16}).grid;
      const x0 = Math.floor(Math.min(painting.start.x, end.x) / g) * g, y0 = Math.floor(Math.min(painting.start.y, end.y) / g) * g;
      const x1 = Math.ceil(Math.max(painting.start.x, end.x) / g) * g, y1 = Math.ceil(Math.max(painting.start.y, end.y) / g) * g;
      painting = null; adding = null; draw();
      queue({op: "paint", layer: "Collision", value: Number($("paint-value").value), rect: [x0, y0, Math.max(g, x1 - x0), Math.max(g, y1 - y0)]});
      return;
    }
    if (!drag?.moved) { drag = null; return; }
    const {dx, dy} = drag; drag = null;
    if (selected.kind === "ent") {
      const op = {op: "move_prop", iid: selected.item.iid, px: [selected.item.px[0] + dx, selected.item.px[1] + dy]};
      if ($("snap").checked && selected.item.kind === "Prop") op.snap_to_floor = true;
      queue(op);
    } else {
      queue({op: "move_card", id: String(selected.id).split("@")[0], dx, dy});
    }
  });
  document.addEventListener("keydown", event => {
    if (event.key === "Delete" && selected && !/INPUT|TEXTAREA/.test(document.activeElement.tagName)) { event.preventDefault(); remove(); }
    if (event.key === "Escape") { adding = null; draw(); }
  });
  document.querySelectorAll("[data-layer]").forEach(box => box.onchange = draw);
  $("zoom").onchange = draw;
  $("add-prop").onclick = () => { adding = "prop"; draw(); status("Click where the prop's top-left goes (Escape cancels)."); };
  $("add-card").onclick = () => { adding = "card"; draw(); status("Click where the card goes (Escape cancels)."); };
  $("paint").onclick = () => { adding = "paint"; draw(); status("Drag a rectangle to paint the chosen cell value (Escape cancels)."); };
  $("preview").onclick = () => run("preview");
  $("apply").onclick = () => run("apply");
  $("undo").onclick = () => run("undo");
  $("goto").onclick = async () => {
    const res = await fetch("/api/game-goto", {method: "POST", headers: {"Content-Type": "application/json"}, body: JSON.stringify({room})});
    const sent = await res.json();
    if (!res.ok) return status(`Could not ask the game: ${sent.error || res.status}`, true);
    $("goto-status").textContent = "asked the running game…";
    for (let i = 0; i < 120; i++) {
      await new Promise(r => setTimeout(r, 1000));
      const now = await (await fetch("/api/game-goto", {cache: "no-store"})).json();
      if (now.id !== sent.id) continue;
      $("goto-status").innerHTML = now.picture_url ? `in the game: <a href="${esc(now.picture_url)}" target="_blank">photograph</a>`
        : esc(`${now.state}${now.detail ? ": " + now.detail : ""}`);
      if (now.picture_url || now.state === "failed") return;  // the file is saved a few frames after the request
    }
    $("goto-status").textContent += " (no answer: is a development build of the game running from this checkout?)";
  };
  $("clear").onclick = () => { pending = []; $("ops").value = ""; $("pending-count").textContent = ""; };
  $("ops").oninput = () => { try { pending = JSON.parse($("ops").value || "[]"); $("pending-count").textContent = `(${pending.length})`; } catch {} };
  addEventListener("resize", () => model && draw());
  load();
})();
