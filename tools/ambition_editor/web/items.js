/* The overview and the item kinds beside sprites: music, sound effects, fonts and worlds.
   Every item has one shape (`asset_index/kinds.py`), so one list and one detail page serve all. */
(function () {
  "use strict";
  const C = window.ART_CATALOG;
  if (!C) return;
  const items = C.items;
  const esc = value => String(value ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"})[c]);
  const app = () => document.getElementById("app");
  const query = () => document.getElementById("q").value.trim().toLowerCase();
  const KINDS = {music: "Music", sfx: "Sound effects", font: "Fonts", world: "Worlds"};
  const VIEW = {music: "music", sfx: "sound", font: "fonts", world: "worlds"};
  const STATE_CLASS = {present: "c-ok", missing: "c-warn", stale: "c-warn", unregistered: "c-info", excluded: "c-info", unknown: "c-info"};
  const chip = state => `<span class="chip ${STATE_CLASS[state] || "c-info"}">${esc(state)}</span>`;
  const editor = (path, line) => C.repo_abs ? `vscode://file/${path.startsWith("/") ? path : C.repo_abs + "/" + path}${line ? ":" + line : ""}` : `${C.repo_href}/${path}`;
  const source = (path, line, label = path) => `<a href="${esc(editor(path, line))}" title="Open ${esc(path)} in the editor"><code>${esc(label)}${line ? ":" + line : ""}</code></a>`;
  const itemLink = (id, text) => Object.hasOwn(C.item_labels, id) ? `<a href="#item/${encodeURIComponent(id)}">${esc(text || C.item_labels[id])}</a>` : `<code>${esc(id)}</code>`;
  const R = () => window.AssetReviews;
  // One player for the whole page, docked at the bottom: it says what is playing and links to it.
  const bar = document.createElement("div");
  bar.className = "now-playing"; bar.hidden = true;
  bar.innerHTML = `<span class="np-label"></span>
    <button type="button" class="ghost np-prev" title="Previous section ( [ )">⏮</button><audio controls preload="none"></audio><button type="button" class="ghost np-next" title="Next section ( ] )">⏭</button>
    <button type="button" class="ghost np-close" title="Stop">✕</button>
    <div class="np-track" title="Click to play from here"><div class="np-sections"></div><div class="np-head"></div></div>`;
  document.body.append(bar);
  const player = bar.querySelector("audio"), label = bar.querySelector(".np-label");
  const track = bar.querySelector(".np-track"), sectionsEl = bar.querySelector(".np-sections"), head = bar.querySelector(".np-head");
  const title = document.title;
  // `current` is the item id and the exact file: one track can offer several renders.
  let current = null, currentItem = null;
  const played = {};  // furthest second heard, by file, for music reviews
  const keyOf = (id, href) => id + "|" + (href || items[id]?.media?.href || "");
  function sync() {
    const playing = current && !player.paused;
    document.title = current ? `${playing ? "▶" : "⏸"} ${items[currentItem]?.display || currentItem} · ${title}` : title;
    document.querySelectorAll("[data-play]:not([data-section])").forEach(b => {
      const on = keyOf(b.dataset.play, b.dataset.href) === current;
      b.textContent = on && playing ? "⏸" : "▶";
      b.closest("tr")?.classList.toggle("playing", on);
    });
  }
  function play(id, href, note, section) {
    const item = items[id];
    const audioHref = href || (item?.media?.type === "audio" ? item.media.href : null);
    if (!item || !audioHref) return;
    const key = keyOf(id, audioHref);
    if (current === key) {
      if (section) seekSection(section);
      else player.paused ? player.play() : player.pause();
      return;
    }
    current = key; currentItem = id; chapters = [];
    player.src = audioHref; player.dataset.href = audioHref;
    const what = note || (item.media?.unpublished ? "the music tool's unpublished render" : "");
    label.innerHTML = `<b>Now playing</b> ${itemLink(id)} <small>${esc(KINDS[item.kind] || item.kind)}${what ? " · " + esc(what) : ""}</small>`;
    bar.hidden = false; document.body.classList.add("has-player");
    drawTrack();
    const src = player.src;
    chaptersOf(player.dataset.href).then(rows => {
      if (player.src !== src) return;  // another file started meanwhile
      chapters = rows; drawTrack();
      if (section) seekSection(section);
    });
    player.play();
  }

  /* The sections of the file playing, from its own chapter comments: the
     renderer writes `CHAPTERnnn` / `CHAPTERnnnNAME` (render/export.py), the
     chapters VLC lists. A file without them shows a plain seek strip. */
  let chapters = [];
  const chapterCache = new Map();
  function chaptersOf(href) {
    if (!chapterCache.has(href)) chapterCache.set(href, readHead(href).then(parseChapters).catch(() => []));
    return chapterCache.get(href);
  }
  // The first 256 KiB of a file, which hold its comment header.
  async function readHead(href, limit = 262144) {
    const response = await fetch(href, {headers: {Range: `bytes=0-${limit - 1}`}});
    if (!response.ok) return new Uint8Array();
    const reader = response.body.getReader(), parts = [];
    let size = 0;
    while (size < limit) {
      const {done, value} = await reader.read();
      if (done) break;
      parts.push(value); size += value.length;
    }
    reader.cancel().catch(() => {});  // a server that ignored the range sends the whole file
    const out = new Uint8Array(size);
    let at = 0;
    for (const part of parts) { out.set(part, at); at += part.length; }
    return out;
  }
  // Packet `wanted` of an Ogg stream: its segments, joined across pages.
  function oggPacket(bytes, wanted) {
    let pos = 0, packet = 0, parts = [];
    while (pos + 27 <= bytes.length && bytes[pos] === 0x4f && bytes[pos + 1] === 0x67 && bytes[pos + 2] === 0x67 && bytes[pos + 3] === 0x53) {
      const count = bytes[pos + 26], table = pos + 27;
      let data = table + count;
      for (let i = 0; i < count; i++) {
        const lacing = bytes[table + i];
        if (packet === wanted) parts.push(bytes.subarray(data, data + lacing));
        data += lacing;
        if (lacing < 255) {
          if (packet === wanted) return parts.reduce((all, part) => { const joined = new Uint8Array(all.length + part.length); joined.set(all); joined.set(part, all.length); return joined; }, new Uint8Array());
          packet++;
        }
      }
      pos = data;
    }
    return null;
  }
  function parseChapters(bytes) {
    const packet = oggPacket(bytes, 1);  // Vorbis and Opus both carry their comments in the second packet
    if (!packet) return [];
    const ascii = (from, n) => String.fromCharCode(...packet.subarray(from, from + n));
    const start = packet[0] === 3 && ascii(1, 6) === "vorbis" ? 7 : ascii(0, 8) === "OpusTags" ? 8 : -1;
    if (start < 0) return [];
    const view = new DataView(packet.buffer, packet.byteOffset, packet.byteLength), text = new TextDecoder();
    let at = start + 4 + view.getUint32(start, true);
    const count = view.getUint32(at, true), tags = {};
    at += 4;
    for (let i = 0; i < count && at + 4 <= packet.length; i++) {
      const n = view.getUint32(at, true), entry = text.decode(packet.subarray(at + 4, at + 4 + n));
      at += 4 + n;
      const cut = entry.indexOf("=");
      if (cut > 0) tags[entry.slice(0, cut).toUpperCase()] = entry.slice(cut + 1);
    }
    const rows = [];
    for (let n = 1; tags[`CHAPTER${String(n).padStart(3, "0")}`]; n++) {
      const key = `CHAPTER${String(n).padStart(3, "0")}`;
      const [h, m, s] = tags[key].split(":").map(Number);
      const name = tags[key + "NAME"] || tags[key + "ID"] || `section ${n}`;
      if (![h, m, s].some(Number.isNaN)) rows.push({id: tags[key + "ID"] || name, name, at: h * 3600 + m * 60 + s});
    }
    return rows.sort((a, b) => a.at - b.at);
  }

  const clock = t => `${Math.floor(t / 60)}:${String(Math.floor(t % 60)).padStart(2, "0")}`;
  // The strip under the player: one block per section, as long as it plays.
  function drawTrack() {
    const length = player.duration;
    if (!isFinite(length) || !length) { sectionsEl.innerHTML = ""; head.style.left = "0"; return; }
    const form = Object.fromEntries((items[currentItem]?.score?.form_sections || []).map(row => [row.id, row]));
    sectionsEl.innerHTML = chapters.map((c, i) => {
      const end = chapters[i + 1]?.at ?? length, role = form[c.id]?.role, energy = form[c.id]?.energy;
      return `<div class="np-section" style="left:${c.at / length * 100}%;width:${(end - c.at) / length * 100}%;--e:${energy ?? 0.5}"
        title="${esc(`${c.id}${c.name !== c.id ? ": " + c.name : ""} · ${clock(c.at)}–${clock(end)}${role ? " — " + role : ""}`)}"><button type="button" class="np-name" data-at="${c.at}">${esc(c.id)}</button></div>`;
    }).join("");
    moveHead();
  }
  function moveHead() {
    const length = player.duration, t = player.currentTime;
    if (!isFinite(length) || !length) return;
    head.style.left = `${t / length * 100}%`;
    const now = chapters.findLastIndex(c => c.at <= t + 0.05);
    sectionsEl.querySelectorAll(".np-section").forEach((b, i) => b.classList.toggle("now", i === now));
  }
  function seekTo(t) {
    player.currentTime = Math.max(0, Math.min(t, (player.duration || t) - 0.05));
    if (player.paused) player.play();
    moveHead();
  }
  function seekSection(id) {
    const row = chapters.find(c => c.id === id || c.name === id);
    if (!row) return;
    if (isFinite(player.duration)) seekTo(row.at);
    else player.addEventListener("loadedmetadata", () => seekTo(row.at), {once: true});
  }
  // To the previous section start, or to this one's when more than two seconds in.
  function step(direction) {
    if (!current || !chapters.length) return;
    const t = player.currentTime, now = Math.max(0, chapters.findLastIndex(c => c.at <= t + 0.05));
    const target = direction > 0 ? chapters[now + 1] : (t - chapters[now].at > 2 ? chapters[now] : chapters[Math.max(0, now - 1)]);
    if (target) seekTo(target.at);
  }
  track.addEventListener("click", event => {
    if (!isFinite(player.duration)) return;
    // A section's name starts it; anywhere else plays from that point.
    const name = event.target.closest(".np-name"), box = track.getBoundingClientRect();
    seekTo(name ? +name.dataset.at : (event.clientX - box.left) / box.width * player.duration);
  });
  track.addEventListener("mousemove", event => {
    if (!isFinite(player.duration)) return;
    const box = track.getBoundingClientRect();
    track.title = `Play from ${clock((event.clientX - box.left) / box.width * player.duration)}`;
  });
  bar.querySelector(".np-prev").onclick = () => step(-1);
  bar.querySelector(".np-next").onclick = () => step(1);
  document.addEventListener("keydown", event => {
    const active = document.activeElement || {};
    if (/^(INPUT|SELECT|TEXTAREA)$/.test(active.tagName || "") || active.isContentEditable || event.ctrlKey || event.metaKey || event.altKey) return;
    if (event.key === "[" || event.key === "]") { event.preventDefault(); step(event.key === "]" ? 1 : -1); }
  });
  ["loadedmetadata", "durationchange"].forEach(type => player.addEventListener(type, drawTrack));
  player.addEventListener("timeupdate", moveHead);
  player.addEventListener("seeked", moveHead);
  ["play", "pause", "ended"].forEach(type => player.addEventListener(type, sync));
  player.addEventListener("timeupdate", () => {
    const href = player.dataset.href, row = played[href] || (played[href] = {seconds: 0, fraction: 0});
    row.seconds = Math.max(row.seconds, player.currentTime);
    if (player.duration) row.fraction = Math.max(row.fraction, player.currentTime / player.duration);
  });
  bar.querySelector(".np-close").onclick = () => { player.pause(); player.removeAttribute("src"); current = null; bar.hidden = true; document.body.classList.remove("has-player"); sync(); };
  document.addEventListener("click", event => {
    const button = event.target.closest("[data-play]");
    if (button) { event.preventDefault(); play(button.dataset.play, button.dataset.href, button.dataset.note, button.dataset.section); }
  });
  window.addEventListener("hashchange", () => setTimeout(sync, 0));
  // How far a file was heard, for a review of it.
  const heard = href => ({...(played[href] || {seconds: 0, fraction: 0})});

  function families() {
    const libraries = C.families?.libraries || [];
    if (!libraries.length) return `<p class="empty">Producer status is unavailable. ${esc(C.families?.notice || "")}</p>`;
    return libraries.map(lib => `<h3>${esc(lib.id)} <small><code>${esc(lib.manifest)}</code></small></h3>
      <table class="tbl"><thead><tr><th>Family</th><th>State</th><th>Units</th><th>Why</th><th>Make it</th></tr></thead><tbody>
      ${Object.entries(lib.families).map(([name, f]) => `<tr><td>${esc(name)}</td><td>${chip(f.state)}</td><td>${esc(f.units)}</td>
        <td>${(f.stale_units || []).slice(0, 2).map(u => `<details><summary>${esc(u.reason)}</summary>${(u.changed || []).slice(0, 12).map(p => `<div><code>${esc(p)}</code></div>`).join("")}</details>`).join("") || (f.unchecked_units ? `${esc(f.unchecked_units)} unit(s) unchecked` : "")}</td>
        <td>${f.state === "present" ? "" : `<code>${esc(fixFor(name))}</code>`}</td></tr>`).join("")}</tbody></table>`).join("");
  }
  function fixFor(family) {
    const kind = Object.values(C.kinds || {}).find(k => k.family === family);
    return kind?.fix || C.families?.make || "scripts/setup/generated_content.sh";
  }

  function search(terms) {
    const hit = text => terms.every(t => text.toLowerCase().includes(t));
    const found = Object.values(items).filter(i => hit(i.id + " " + i.display + " " + i.tags.join(" ") + " " + (i.score?.description || "")));
    const characters = Object.entries(C.inventory?.identities || {}).filter(([key, a]) =>
      hit([key, a.display, (a.catalog.tags || []).join(" "), JSON.stringify(a.catalog.cast || {})].join(" ")));
    const images = Object.values(C.assets || {}).filter(a => hit(a.id + " " + a.display + " " + (a.tags || []).join(" ")));
    app().innerHTML = `<h1>Search <small>${esc(terms.join(" "))}</small></h1>
      <section class="box"><h2>Characters (${characters.length})</h2>${characters.slice(0, 60).map(([key, a]) => `<a href="#character/${encodeURIComponent(key)}">${esc(a.display)}</a>`).join(" · ") || '<p class="empty">None.</p>'}</section>
      <section class="box"><h2>Images (${images.length})</h2>${images.slice(0, 60).map(a => `<a href="#asset/${encodeURIComponent(a.id)}">${esc(a.display)}</a>`).join(" · ") || '<p class="empty">None.</p>'}
        ${images.length > 60 ? '<p><a href="#gallery">All matches in Images</a></p>' : ""}</section>
      <section class="box"><h2>Music, sound, fonts and worlds (${found.length})</h2>${found.length ? table("items-found", found, {kind: true, limit: 300}) : '<p class="empty">None.</p>'}</section>`;
    wireTables(() => search(terms));
  }

  function overview() {
    const terms = query().split(/\s+/).filter(Boolean);
    if (terms.length) return search(terms);
    const counts = C.counts, status = C.unit_status;
    const cards = [{title: "Characters", href: "#characters", n: counts.characters,
      line: C.inventory.profile.state === "available" ? `${status.missing || 0} art bundles missing, ${(status.partial || 0) + (status.stale || 0)} stale, ${status["possibly-stale"] || 0} possibly stale` : "catalog unavailable"}];
    for (const [key, c] of Object.entries(C.categories || {}).sort((a, b) => a[1].order - b[1].order)) {
      if (key === "characters" || !(c.assets || 0)) continue;
      cards.push({title: c.label, href: "#cat/" + key, n: c.assets, line: key === "other" ? "no rule classified these: worth a look"
        : `${c.used || 0} used by the game${c.tier_copies ? ` · ${c.tier_copies} tier copies` : ""}`});
    }
    for (const [kind, title] of Object.entries(KINDS)) {
      const k = C.kinds?.[kind];
      if (!k) continue;
      const states = Object.entries(k.states).map(([s, n]) => `${n} ${s}`).join(", ");
      cards.push({title, href: "#" + VIEW[kind], n: k.count, line: (states || "none") + (k.notices.length ? " · notice" : "")});
    }
    const {reviews, backlog} = R().counts();
    cards.push({title: "Reviews", href: "#reviews", n: reviews, line: `${backlog} need work`});
    const attention = Object.values(C.attention).sort((a, b) => a.kind.localeCompare(b.kind) || a.name.localeCompare(b.name));
    const notices = Object.entries(C.kinds || {}).flatMap(([kind, k]) => k.notices.map(n => `<p class="stamp stale">${esc(KINDS[kind] || kind)}: ${esc(n)}</p>`));
    app().innerHTML = `<h1>Assets</h1>
      <p class="lede">Everything the selected game ships or declares, what is missing or stale, and how to make it. Open any item to play or view it, see its source and where the game uses it, and review it.</p>
      ${notices.join("")}
      <div class="cards">${cards.map(c => `<a class="card overview-card" href="${c.href}"><b>${esc(c.title)}</b><span class="big">${esc(c.n)}</span><span class="n">${esc(c.line)}</span></a>`).join("")}</div>
      <section class="box"><h2>Generated content by producer</h2>${families()}</section>
      <section class="box"><h2>Needs attention (${attention.length})</h2>
        ${attention.length ? table("items-attention", attention, {kind: true, limit: 200}) : '<p class="empty">Every music, sound, font and world item is present.</p>'}</section>`;
    wireTables(overview);
  }

  /* One table of items, sorted by a click on a column header (`table_sort.js`).
     Each table (by `id`) keeps its own sort while the page is open. */
  const sorts = {};
  const useCount = item => item.uses_count ?? item.uses.length;
  function earlierRenderCount(item) {
    const count = item.older_renders?.length;
    return count ? ` · ${count} earlier ${count === 1 ? "render" : "renders"}` : "";
  }
  // A date from Git; `exact` false: the score came in with an import, so it is no later than this.
  const dateCell = (at, exact) => at ? `<time datetime="${esc(at)}" title="${esc(at)}">${exact ? "" : "≤ "}${esc(at.slice(0, 10))}</time>` : '<small>Unknown</small>';
  const Recency = window.ArtRecency;
  const DAY = 24 * 3600 * 1000;
  const changedWithin = (item, days) => item.changed_at && Date.now() - Date.parse(item.changed_at) <= days * DAY;
  function table(id, rows, {kind: withKind = false, added: withAdded = false, modified: withModified = false, limit = 1000, by = "", dir = 1} = {}) {
    const state = sorts[id] || (sorts[id] = {by, dir});
    const cols = {
      play: {label: ""},
      ...(withKind ? {kind: {label: "Kind", value: i => KINDS[i.kind] || i.kind}} : {}),
      name: {label: "Name", value: i => i.display},
      ...(withAdded ? {
        added: {label: "Created", title: "When the score was first committed, and by which model: the score's created: line, or Git; ≤ marks a score whose earlier history is not at hand", value: i => Date.parse(i.added_at) || null, first: -1},
        composed: {label: "Composed", title: "When the composition the score is now was made, and by which model: the score's composed: line, or Git (a rework archives the old version as <cue>_vN)", value: i => Date.parse(i.composed_at) || null, first: -1},
        changed: {label: "Changed", title: "The newest commit that changed the score, a tweak or a rework (Git)", value: i => Date.parse(i.changed_at) || null, first: -1},
        by: {label: "By", title: "The model that made the newest change (Git; a commit with no model trailer is GPT, by Jon's rule)", value: i => i.changed_by || null},
      } : {}),
      ...(withModified ? {modified: {label: "Modified", title: "Sort by last modification", value: Recency.value, first: -1}} : {}),
      state: {label: "State", value: i => i.state},
      uses: {label: "Uses", value: i => useCount(i) || null, first: -1},
      review: {label: "Review", title: "The newest review's score", value: i => R().latest(i.id)?.score ?? null, first: -1},
      why: {label: "Why", value: i => i.reasons[0] || null},
    };
    rows = TableSort.apply(rows, cols, state).slice(0, limit);
    return `<table class="tbl" id="${esc(id)}"><thead><tr>${TableSort.headers(cols, state)}</tr></thead><tbody>
      ${rows.map(i => `<tr><td>${i.media?.type === "audio" ? `<button type="button" class="ghost" data-play="${esc(i.id)}" title="Play ${esc(i.display)}">▶</button>` : ""}</td>
        ${withKind ? `<td>${esc(KINDS[i.kind] || i.kind)}</td>` : ""}
        <td>${itemLink(i.id)}<br><small><code>${esc(i.name)}</code>${earlierRenderCount(i)}</small></td>${withAdded ? `<td>${dateCell(i.added_at, i.added_exact)}${i.added_by ? `<br><small>${esc(i.added_by)}</small>` : ""}</td><td>${dateCell(i.composed_at, true)}${i.composed_by ? `<br><small>${esc(i.composed_by)}</small>` : ""}</td><td>${dateCell(i.changed_at, true)}</td><td><small>${esc(i.changed_by || "")}</small></td>` : ""}${withModified ? `<td>${Recency.date(i)}</td>` : ""}<td>${chip(i.state)}</td><td>${useCount(i) || ""}</td>
        <td>${R().chip(R().latest(i.id))}${i.reviews?.score_changed ? ' <span title="The score changed after this review">⚠</span>' : ""}</td>
        <td>${i.reasons.length ? `<small>${esc(i.reasons[0])}</small>` : ""}</td></tr>`).join("")}</tbody></table>`;
  }

  function wireTables(redraw) {
    for (const [id, state] of Object.entries(sorts)) TableSort.wire(document.getElementById(id), state, redraw);
  }

  const filters = {};
  function list(kind) {
    const all = Object.values(items).filter(i => i.kind === kind);
    const k = C.kinds?.[kind] || {notices: [], states: {}};
    const terms = query().split(/\s+/).filter(Boolean);
    const f = filters[kind] || (filters[kind] = {state: "", used: "", changed: ""});
    let rows = all.filter(i => terms.every(t => (i.id + " " + i.display + " " + i.tags.join(" ") + " " + (i.score?.description || "")).toLowerCase().includes(t)));
    if (f.state) rows = rows.filter(i => i.state === f.state);
    if (f.used) rows = rows.filter(i => f.used === "used" ? i.uses.length : f.used === "unused" ? !i.uses.length : f.used === "reviewed" ? R().latest(i.id) : !R().latest(i.id));
    // Songs to listen to again: changed after their newest review, or changed lately.
    if (f.changed) rows = rows.filter(i => f.changed === "since-review" ? i.reviews?.score_changed : changedWithin(i, Number(f.changed)));
    // By name, and a click on a column header sorts by that column.
    rows.sort((a, b) => a.display.localeCompare(b.display) || a.id.localeCompare(b.id));
    const facet = (group, key, label) => `<button type="button" class="ghost${f[group] === key ? " on" : ""}" data-filter="${group}" data-key="${esc(key)}">${esc(label)}</button>`;
    app().innerHTML = `<h1>${esc(KINDS[kind])} <small>${rows.length} of ${all.length}</small></h1>
      ${k.notices.map(n => `<p class="stamp stale">${esc(n)}</p>`).join("")}
      <p class="controls">${facet("state", "", "all")}${Object.entries(k.states).map(([s, n]) => facet("state", s, `${s} (${n})`)).join("")}
        · ${facet("used", "", "any use")}${facet("used", "used", "used in game text")}${facet("used", "unused", "no use found")}
        ${facet("used", "reviewed", "reviewed") + facet("used", "unreviewed", "never reviewed")}
        ${kind === "music" ? `· ${facet("changed", "", "any time")}${facet("changed", "since-review", "changed since its review")}${facet("changed", "7", "changed this week")}${facet("changed", "30", "changed this month")}` : ""}
        · make: <code>${esc(k.fix || "")}</code></p>
      ${rows.length ? table("items-" + kind, rows, {modified: true, ...(kind === "music" ? {added: true, by: "changed", dir: -1} : {})}) : '<p class="empty">Nothing matches.</p>'}`;
    app().querySelectorAll("[data-filter]").forEach(b => b.onclick = () => { f[b.dataset.filter] = b.dataset.key; list(kind); });
    wireTables(() => list(kind));
    sync();
  }

  function audioDate(seconds, label) {
    if (!Number.isFinite(seconds)) return "";
    const date = new Date(seconds * 1000).toISOString();
    return ` · ${label} <time datetime="${esc(date)}">${esc(date.slice(0, 16).replace("T", " "))} UTC</time>`;
  }

  function media(item) {
    if (!item.media) return "";
    if (item.media.type === "audio") {
      const playback = `<p><button type="button" class="play-big" data-play="${esc(item.id)}">▶</button> Play ${esc(item.display)}</p>`;
      if (item.kind !== "music") return playback;
      const {render_hash, rendered_at, unpublished, href} = item.media;
      const label = unpublished ? "Unpublished preview" : item.details.selected === false ? "Workspace audio" : "Game audio";
      const file = item.files.find(row => row.href === href);
      const date = Number.isFinite(rendered_at) ? audioDate(rendered_at, "Rendered") : audioDate(file?.mtime, "File date");
      return playback + `<p class="n">${label}${render_hash ? ` · <code>${esc(render_hash)}</code>` : ""}${date}</p>`;
    }
    if (item.media.type === "font") {
      const family = "asset-font-" + item.name.replace(/[^A-Za-z0-9]/g, "_");
      return `<style>@font-face { font-family: "${family}"; src: url("${esc(item.media.href)}"); }</style>
        <p style="font-family:'${family}'; font-size: 32px; margin: 8px 0">The quick brown fox jumps over the lazy dog</p>
        <p style="font-family:'${family}'; font-size: 18px">ABCDEFGHIJKLMNOPQRSTUVWXYZ abcdefghijklmnopqrstuvwxyz 0123456789 !?&amp;@#</p>`;
    }
    return "";
  }

  function breakableSounds(groups) {
    return groups.map(group => {
      const look = group.look || "Breakable surface";
      const title = group.asset ? `<a href="#asset/${encodeURIComponent(group.asset)}">${esc(look)}</a>` : esc(look);
      const locations = group.rooms?.map(({world, room}) =>
        `<a href="#item/${encodeURIComponent(world)}?room=${encodeURIComponent(room)}">${esc(room)}</a>`).join(" · ");
      const heading = `<p><strong>${title}</strong> · ${esc(group.material || "Default response")} · ${esc(group.style)}</p>`;
      const placements = group.placements?.map(id => `<code>${esc(id)}</code>`).join(", ");
      const context = placements || locations || "Default when placed as breakable";
      return `${heading}<p class="n">${context}</p>
        <div class="tablebox"><table class="tbl"><thead><tr><th>Event</th><th>Sound</th><th>Source</th></tr></thead><tbody>
        ${group.cues.map(({event, id, path, line, procedural}) => {
          const sound = items[id], name = id.slice(4);
          const play = sound?.media?.type === "audio"
            ? `<button type="button" class="ghost" data-play="${esc(id)}" aria-label="Play ${esc(name)} for ${esc(event.toLowerCase())}">▶</button>` : "";
          const status = play ? "" : ` <small>${procedural ? "Synthesized in game" : sound ? "Preview unavailable" : "Cue absent from the sound index"}</small>`;
          return `<tr><th scope="row">${esc(event)}</th><td>${play} ${sound ? itemLink(id, name) : `<code>${esc(name)}</code>`}${status}</td>
            <td>${source(path, line, path.split("/").pop())}</td></tr>`;
        }).join("")}</tbody></table></div>`;
    }).join("") + (groups.some(group => group.conditional_hit)
      ? '<p class="n">A nonlethal hit can use the attacking move’s sound.</p>' : "");
  }

  const roomAnchor = id => "room-" + String(id).replace(/[^A-Za-z0-9_-]/g, "_");
  const worldStem = item => item.id.slice(item.id.indexOf(":") + 1);
  const studyLink = (item, room) => `scene.html?scene=${encodeURIComponent(room.scenery_recipe)}&room=${encodeURIComponent(worldStem(item) + "/" + room.id)}`;
  /** Links from a room to Scene Composer: the study that dresses it, and its scenery as the game places it. */
  function sceneryLinks(item, r) {
    const placed = r.scenery_cards ? `<a href="scene.html?room=${encodeURIComponent(worldStem(item) + "/" + r.id)}">As placed (${r.scenery_cards} cards)</a>` : "";
    const study = r.scenery_recipe ? `<a href="${studyLink(item, r)}">Edit study</a>` : "";
    return [study, placed].filter(Boolean).join(" · ");
  }
  function roomPanel(item, r) {
    const pv = item.preview, stem = worldStem(item);
    const music = [r.music_track && itemLink("music:" + r.music_track, r.music_track), r.fight_music_track && itemLink("music:" + r.fight_music_track, r.fight_music_track + " (fight)")].filter(Boolean).join(" · ");
    return `<h3>${esc(r.id)}</h3>
      <p class="room-actions">${r.scenery_recipe ? `<a class="button" href="${studyLink(item, r)}">Edit scenery with room collision</a>` : ""}
        ${r.scenery_cards ? `<a class="button" href="scene.html?room=${encodeURIComponent(stem + "/" + r.id)}">Scenery as placed in the room (${r.scenery_cards} cards)</a>` : ""}
        ${!r.scenery_recipe && !r.scenery_cards ? '<span class="empty">No layered scenery: the room shows its backdrop only.</span>' : ""}
        ${window.AssetEdits.served ? `<a class="button" href="dress.html?room=${encodeURIComponent(stem + "/" + r.id)}">Dress this room: move, add and delete props and cards</a>` : ""}</p>
      ${pv?.rooms?.[r.id] ? `<a href="${esc(pv.rooms[r.id])}" title="Open the room full size"><img class="room-panel-thumb" src="${esc(pv.rooms[r.id])}" alt="Layout of ${esc(r.id)}"></a>` : ""}
      <table class="tbl"><tr><th>Size</th><td>${esc((r.size || []).join("×"))}</td></tr>
        <tr><th>At</th><td>${esc((r.at || []).join(", "))}${r.depth ? ` · depth ${esc(r.depth)}` : ""}</td></tr>
        ${r.parallax_theme ? `<tr><th>Parallax</th><td>${esc(r.parallax_theme)}</td></tr>` : ""}${r.biome ? `<tr><th>Biome</th><td>${esc(r.biome)}</td></tr>` : ""}
        ${music ? `<tr><th>Music</th><td>${music}</td></tr>` : ""}</table>
      <p><a href="#${esc(roomAnchor(r.id))}" class="room-row-link">Row in the room table</a></p>
      ${window.AssetEdits.served ? `<div class="room-owners" data-world="${esc(stem)}" data-room="${esc(r.id)}"><p class="n">Loading who owns what…</p></div>` : ""}`;
  }
  /** Each object's one owner and the command or file that changes it (`room owners`). */
  async function loadRoomOwners(el) {
    if (!el) return;
    try {
      const res = await fetch(`/api/room-owners?world=${encodeURIComponent(el.dataset.world)}&room=${encodeURIComponent(el.dataset.room)}`, {cache: "no-store"});
      const doc = await res.json();
      if (!res.ok) throw new Error(doc.error || res.status);
      const room = doc.rows[0], groups = new Map();
      for (const row of doc.rows.slice(1)) {
        const key = row.owner === room.owner && row.edit === room.edit ? "(room owner)" : (row.owner || "UNOWNED");
        if (!groups.has(key)) groups.set(key, {edit: row.edit, objects: [], issue: row.issue});
        groups.get(key).objects.push(row.object);
      }
      el.innerHTML = `<h4>Who owns what</h4>
        <p><b>Room:</b> ${esc(room.owner)} — ${esc(room.edit)}${room.issue ? `<br><span class="err">${esc(room.issue)}</span>` : ""}</p>
        <table class="tbl"><tbody>${[...groups].map(([owner, g]) => `<tr><th scope="row">${esc(owner)}</th>
          <td>${g.objects.length} object${g.objects.length === 1 ? "" : "s"}${g.edit && owner !== "(room owner)" ? ` — ${esc(g.edit)}` : ""}
          ${!owner || owner === "UNOWNED" ? `<br><span class="err">${esc(g.issue)}</span>` : ""}
          <details><summary>list</summary>${g.objects.map(o => `<code>${esc(o)}</code>`).join("<br>")}</details></td></tr>`).join("")}</tbody></table>`;
    } catch (error) {
      el.innerHTML = `<p class="err">Owners unavailable: ${esc(error.message)}</p>`;
    }
  }
  /** Zoom (wheel, at the cursor), pan (drag), select (click) and frame (double-click) on a world map. */
  function wireMap(item, roomId) {
    const viewport = app().querySelector(".map-viewport"), layer = viewport?.querySelector(".map-layer");
    if (!layer) return;
    const panel = app().querySelector(".room-panel"), rooms = new Map((item.details.rooms || []).map(r => [String(r.id), r]));
    const boxes = [...layer.querySelectorAll(".room-box")];
    const [, , bw] = item.preview.bounds;
    let s = 1, tx = 0, ty = 0;
    const apply = () => {
      layer.style.transform = `translate(${tx}px,${ty}px) scale(${s})`;
      layer.style.setProperty("--s", s);
      const unit = viewport.clientWidth / bw * s;  // screen pixels per world unit
      for (const box of boxes) box.classList.toggle("labelled", rooms.get(box.dataset.roomId).size[0] * unit > 70);
    };
    const fit = () => {  // the whole world, centred; the box is no taller than the map needs
      viewport.style.height = Math.max(320, Math.min(innerHeight * 0.72, layer.offsetHeight)) + "px";
      const vw = viewport.clientWidth, vh = viewport.clientHeight, lw = layer.offsetWidth, lh = layer.offsetHeight;
      s = Math.min(1, vh / lh); tx = (vw - lw * s) / 2; ty = (vh - lh * s) / 2; apply();
    };
    const frame = id => {
      const box = boxes.find(b => b.dataset.roomId === id); if (!box) return;
      const vw = viewport.clientWidth, vh = viewport.clientHeight;
      const x = box.offsetLeft, y = box.offsetTop, w = box.offsetWidth, h = box.offsetHeight;
      s = Math.min(40, Math.max(0.5, 0.6 * Math.min(vw / w, vh / h)));
      tx = vw / 2 - (x + w / 2) * s; ty = vh / 2 - (y + h / 2) * s; apply();
    };
    const select = (id, zoom) => {
      const r = rooms.get(id); if (!r) return;
      boxes.forEach(b => b.classList.toggle("selected", b.dataset.roomId === id));
      panel.innerHTML = roomPanel(item, r);
      loadRoomOwners(panel.querySelector(".room-owners"));
      panel.querySelector(".room-row-link").onclick = event => { event.preventDefault(); document.getElementById(roomAnchor(r.id))?.scrollIntoView({behavior: "smooth", block: "center"}); };
      history.replaceState(null, "", `#item/${encodeURIComponent(item.id)}?room=${encodeURIComponent(id)}`);
      if (zoom) frame(id);
    };
    viewport.addEventListener("wheel", event => {
      event.preventDefault();
      const rect = viewport.getBoundingClientRect(), cx = event.clientX - rect.left, cy = event.clientY - rect.top;
      const next = Math.min(60, Math.max(0.5, s * Math.exp(-event.deltaY * 0.0015)));
      tx = cx - (cx - tx) * next / s; ty = cy - (cy - ty) * next / s; s = next; apply();
    }, {passive: false});
    let drag = null;
    viewport.addEventListener("pointerdown", event => { if (event.button === 0) drag = {x: event.clientX, y: event.clientY, tx, ty, moved: false}; });
    window.addEventListener("pointermove", event => {
      if (!drag) return;
      const dx = event.clientX - drag.x, dy = event.clientY - drag.y;
      if (Math.hypot(dx, dy) > 4) drag.moved = true;
      if (drag.moved) { tx = drag.tx + dx; ty = drag.ty + dy; apply(); }
    });
    window.addEventListener("pointerup", () => setTimeout(() => { drag = null; }), {once: false});
    for (const box of boxes) {
      box.onclick = event => { event.preventDefault(); if (!drag?.moved) select(box.dataset.roomId, false); };
      box.ondblclick = event => { event.preventDefault(); select(box.dataset.roomId, true); };
    }
    app().querySelector(".map-fit").onclick = fit;
    const find = app().querySelector(".map-find");
    find.onchange = () => { if (rooms.has(find.value)) select(find.value, true); };
    fit();
    if (roomId && rooms.has(String(roomId))) { select(String(roomId), true); app().querySelector(".map-tools").scrollIntoView({block: "start"}); }
  }
  function details(item) {
    if (item.kind === "world") {
      const rooms = item.details.rooms || [], pv = item.preview;
      // Room boxes over the map image, placed as fractions of the map; `wireMap` zooms and pans them together.
      const map = pv ? (() => { const [x0, y0, w, h] = pv.bounds; return `<div class="map-tools">
          <input type="search" class="map-find" placeholder="Find a room" list="map-rooms" aria-label="Find a room">
          <datalist id="map-rooms">${rooms.map(r => `<option value="${esc(r.id)}">`).join("")}</datalist>
          <button type="button" class="map-fit">Fit</button>
          <span class="n">Scroll to zoom, drag to pan, click a room; double-click zooms to it. Teal rooms carry layered scenery.</span></div>
        <div class="map-shell"><div class="map-viewport"><div class="map-layer" style="aspect-ratio:${w}/${h}">
          <img src="${esc(pv.world)}" alt="Map of ${esc(item.display)}" draggable="false">
          ${rooms.map(r => `<a class="room-box${r.scenery_cards ? " dressed" : ""}" draggable="false" title="${esc(r.id)}" href="#item/${encodeURIComponent(item.id)}?room=${encodeURIComponent(r.id)}" data-room-id="${esc(r.id)}"
            style="left:${(r.at[0] - x0) / w * 100}%;top:${(r.at[1] - y0) / h * 100}%;width:${r.size[0] / w * 100}%;height:${r.size[1] / h * 100}%"><span>${esc(r.id)}</span></a>`).join("")}
        </div></div><aside class="room-panel" aria-live="polite"><p class="empty">Click a room on the map.</p></aside></div>
        <p class="n">Collision, water and climbable cells and entities, drawn by the LDtk tool; a dashed room is on another depth. <a href="${esc(pv.world)}">Full-size map</a>.</p>`; })() : "";
      return `<h2>Map</h2>${map || '<p class="empty">No preview.</p>'}
        <h2>Rooms (${rooms.length})</h2><div class="tablebox"><table class="tbl"><thead><tr><th>Preview</th><th>Room</th><th>Size</th><th>Music</th><th>Fight music</th><th>Parallax</th><th>Biome</th><th>Scenery</th></tr></thead><tbody>
        ${rooms.map(r => `<tr id="${esc(roomAnchor(r.id))}"><td>${pv?.rooms?.[r.id] ? `<a href="${esc(pv.rooms[r.id])}" title="Open ${esc(r.id)} full size"><img class="room-thumb" loading="lazy" src="${esc(pv.rooms[r.id])}" alt=""></a>` : ""}</td>
          <td>${esc(r.id)}${window.AssetEdits.served ? `<div><button type="button" data-edit-music="${esc(r.id)}" aria-label="Edit music for ${esc(r.id)}">Edit music</button></div>` : ""}</td>
          <td>${esc((r.size || []).join("×"))}</td><td>${r.music_track ? itemLink("music:" + r.music_track, r.music_track) : ""}</td>
          <td>${r.fight_music_track ? itemLink("music:" + r.fight_music_track, r.fight_music_track) : ""}</td><td>${esc(r.parallax_theme || "")}</td><td>${esc(r.biome || "")}</td><td>${sceneryLinks(item, r)}</td></tr>
          ${r.breakable_sounds?.length ? `<tr><td colspan="8"><details id="${esc(roomAnchor(r.id))}-breakables"><summary>Breakable sounds in ${esc(r.id)}</summary>${breakableSounds(r.breakable_sounds)}</details></td></tr>` : ""}`).join("")}</tbody></table></div>`;
    }
    const rows = Object.entries(item.details).filter(([, v]) => v !== null && v !== "" && !(Array.isArray(v) && !v.length));
    return rows.length ? `<h2>Details</h2><table class="tbl">${rows.map(([k, v]) => `<tr><th>${esc(k.replace(/_/g, " "))}</th><td>${esc(Array.isArray(v) ? v.join(", ") : typeof v === "object" ? JSON.stringify(v) : v)}</td></tr>`).join("")}</table>` : "";
  }

  // What is typed in a music review form, by render, until it is saved: the page
  // draws itself again when the reviews arrive or change, and that must not
  // clear a review being written.
  const musicDrafts = new Map();
  const musicRenders = item => [...(item.review_targets || []), ...(item.older_renders || [])];
  function musicReviewNotes(row) {
    return `<p>${R().chip(row)} · Reviewed ${dateCell(row.reviewed_at, true)}</p>
      ${row.notes ? `<p class="review-text">${esc(row.notes)}</p>` : ""}
      ${row.issues.length ? `<p class="n">${esc(row.issues.join(" · "))}</p>` : ""}`;
  }

  function musicRender(item, target, reviews) {
    const k = C.kinds.music || {}, tags = k.issue_tags || [], [low, high] = k.score_range || [1, 10];
    const [old] = reviews;
    const draft = musicDrafts.get(target.version_id);
    const typed = {score: draft?.score ?? old?.score ?? "", notes: draft?.notes ?? old?.notes ?? "",
      issues: draft?.issues ?? old?.issues ?? []};
    const role = target.roles.join(" · ") || "Earlier render";
    return `<article class="box">
      <p><button type="button" class="ghost" data-play="${esc(item.id)}" data-href="${esc(target.href)}"
        data-note="${esc(role + " " + target.render_hash)}" aria-label="Play ${esc(role)} ${esc(target.render_hash)}">▶</button>
        <b>${esc(role)}</b> <code>${esc(target.version_id)}</code>${audioDate(target.rendered_at, "Rendered")}</p>
      ${old ? reviews.map(musicReviewNotes).join("") : R().ready() ? '<p class="n">No review yet.</p>' : ""}
      ${R().writable() ? `<details${draft ? " open" : ""}><summary>${old ? "Edit review" : "Write a review"}</summary>
        <form class="music-review" data-item="${esc(item.id)}" data-version="${esc(target.version_id)}">
        <div class="controls"><label>Score <input name="score" type="number" min="${low}" max="${high}" step="0.1" required value="${esc(typed.score)}"></label>
        <span class="n">1–3 replace · 3–5 major polish · 5–7 acceptable · 7–9 strong · 9–10 standout</span></div>
        <textarea name="notes" rows="3" placeholder="What works, what to change">${esc(typed.notes)}</textarea>
        <div class="controls">${tags.map(t => `<label><input type="checkbox" name="issues" value="${esc(t)}"${typed.issues.includes(t) ? " checked" : ""}> ${esc(t)}</label>`).join(" ")}</div>
        <p class="controls"><button type="submit">Save review</button> <span class="save-state" role="status"></span></p>
        </form></details>` : ""}</article>`;
  }

  // The score's own words: its description and notes, its form, and what plays it.
  function scoreBox(item) {
    const sc = item.score;
    if (!sc) return "";
    const facts = [sc.key, sc.bpm && `${sc.bpm} BPM`, sc.meter, sc.form, sc.one_shot && "one-shot"].filter(Boolean);
    const groups = {};
    sc.instruments.forEach(i => (groups[i.source] ||= []).push(i));
    const summary = Object.entries(groups).map(([source, rows]) => `${rows.length} ${esc(source)}`).join(" · ");
    return `<section class="box"><h2>Score</h2>
      ${sc.title && sc.title !== item.display ? `<p><b>${esc(sc.title)}</b> <small>(the score's title)</small></p>` : ""}
      ${sc.description ? `<p class="review-text">${esc(sc.description)}</p>` : '<p class="empty">The score has no description.</p>'}
      ${facts.length ? `<p>${facts.map(esc).join(" · ")}</p>` : ""}
      ${sc.form_sections?.length && item.media?.type === "audio" ? `<h3>Form</h3><p class="n">▶ plays from that section; <kbd>[</kbd> and <kbd>]</kbd> step between sections while it plays.</p>
        <table class="tbl form-sections"><tbody>${sc.form_sections.map(row => `<tr><td><button type="button" class="ghost" data-play="${esc(item.id)}" data-section="${esc(row.id)}" title="Play from ${esc(row.id)}">▶</button></td>
          <td><b>${esc(row.id)}</b></td><td>${row.energy != null ? `<span class="energy" style="--e:${row.energy}" title="energy ${row.energy}"></span>` : ""}</td><td>${esc(row.role || "")}</td></tr>`).join("")}</tbody></table>`
        : sc.sections.length ? `<p>Sections: ${sc.sections.map(esc).join(" → ")}</p>` : ""}
      ${sc.notes.length ? `<details${sc.description ? "" : " open"}><summary>Notes (${sc.notes.length})</summary>${sc.notes.map(n => `<p class="review-text">${esc(n)}</p>`).join("")}</details>` : ""}
      <h3>Instruments (${sc.instruments.length})</h3><p class="n">${summary}</p>
      <table class="tbl"><thead><tr><th>Part</th><th>Sound</th><th>Source</th></tr></thead><tbody>
        ${sc.instruments.map(i => `<tr><td>${esc(i.name)}${i.group && i.group !== i.name ? ` <small>${esc(i.group)}</small>` : ""}</td><td>${esc(i.sound)}${i.notes ? `<small>${esc(i.notes)}</small>` : ""}</td><td>${esc(i.source)}</td></tr>`).join("")}</tbody></table></section>`;
  }

  // Every commit that touched the score, newest first, and who made it.
  const HISTORY_KIND = {added: "added", revised: "revised", recomposed: "recomposed (a new composition)", renamed: "renamed (took over another score)", moved: "moved",
    archived: "an old version archived", import: "imported (a copy of the earlier history)", removed: "removed"};
  function scoreHistory(item) {
    if (item.kind !== "music") return "";
    const rows = [...(item.score_history || [])].reverse();
    if (!rows.length) return '<section class="box"><h2>History</h2><p class="empty">No Git history for this score.</p></section>';
    return `<section class="box"><h2>History (${rows.length})</h2>
      <p>Created ${dateCell(item.added_at, item.added_exact)}${item.added_by ? ` by ${esc(item.added_by)}` : ""} · composed ${dateCell(item.composed_at, true)}${item.composed_by ? ` by ${esc(item.composed_by)}` : ""}${item.composed_recorded ? "" : " <small>(from Git: the score has no composed: line)</small>"} · last changed ${dateCell(item.changed_at, true)}${item.changed_by ? ` by ${esc(item.changed_by)}` : ""}</p>
      <p class="n">From Git, through the history store's epochs. The model comes from the resource ledger, a Co-Authored-By trailer or a model named in the message; a commit with none of these is GPT, by Jon's rule.</p>
      <table class="tbl"><thead><tr><th>Date</th><th>Change</th><th>By</th><th>Commit</th></tr></thead><tbody>
      ${rows.map(r => `<tr><td>${dateCell(r.date, true)}</td><td>${esc(HISTORY_KIND[r.kind] || r.kind)}</td>
        <td>${esc(r.who || "")}${r.basis && r.basis !== "declared" && r.basis !== "measured" ? ` <small>(${esc(r.basis === "unsigned" ? "no trailer" : r.basis)})</small>` : ""}</td>
        <td><code>${esc(r.segment)} ${esc(r.sha.slice(0, 9))}</code> ${esc(r.subject)}</td></tr>`).join("")}</tbody></table></section>`;
  }

  function musicReviews(item) {
    const rows = R().rowsFor(item.id);
    const renders = musicRenders(item);
    const playable = new Set(renders.map(render => render.version_id));
    const unavailable = rows.filter(row => !playable.has(row.version_id));
    return `<section class="box" id="asset-reviews"><h2>Reviews${R().ready() ? ` (${rows.length})` : ""}</h2>
      ${renders.map(render => musicRender(item, render, rows.filter(row => row.version_id === render.version_id))).join("")}
      ${!renders.length && R().ready() ? '<p class="empty">No local audio previews.</p>' : ""}
      ${unavailable.length ? `<h3>Reviews without local audio</h3>${unavailable.map(row =>
        `<article class="box"><code>${esc(row.version_id)}</code>${musicReviewNotes(row)}</article>`).join("")}` : ""}
      ${!R().ready() ? '<p role="status">Loading reviews…</p>' : R().writable() ? "" :
        '<p class="n">To save a review, open the page with <code>./scripts/asset_inspector.py</code>.</p>'}</section>`;
  }

  function wireMusicReviews() {
    document.querySelectorAll("form.music-review").forEach(form => form.oninput = form.onchange = () => {
      const data = new FormData(form);
      musicDrafts.set(form.dataset.version, {score: data.get("score"), notes: data.get("notes") || "", issues: data.getAll("issues")});
    });
    document.querySelectorAll("form.music-review").forEach(form => form.onsubmit = async event => {
      event.preventDefault();
      const item = items[form.dataset.item], target = musicRenders(item).find(t => t.version_id === form.dataset.version);
      const state = form.querySelector(".save-state"), button = form.querySelector("[type=submit]");
      const data = new FormData(form), heard = played[target.href] || {seconds: 0, fraction: 0};
      const previous = R().rowsFor(item.id).find(row => row.version_id === target.version_id);
      button.disabled = true; state.textContent = "Saving…";
      try {
        const saved = await R().save({id: item.id, version_id: target.version_id, score: Number(data.get("score")), notes: data.get("notes") || "",
          issues: data.getAll("issues"), furthest_played_seconds: Math.max(heard.seconds, previous?.furthest_played_seconds || 0),
          furthest_played_fraction: Math.max(heard.fraction, previous?.furthest_played_fraction || 0)});
        musicDrafts.delete(target.version_id);
        R().changed();
        const again = document.querySelector(`form[data-version="${CSS.escape(target.version_id)}"] .save-state`);
        if (again) again.textContent = `Saved to ${saved.path}`;
      } catch (error) { state.textContent = error.message; button.disabled = false; }
    });
  }

  function detail(id, roomId) {
    const item = items[id];
    if (!item) { app().innerHTML = `<h1>Unknown item</h1><p><code>${esc(id)}</code> is not in this index.</p><a href="#overview">Overview</a>`; return; }
    const usedBy = item.uses.map(u => `<li>${u.item ? itemLink(u.item) + " · " : ""}${u.line ? source(u.file, u.line) : esc(u.where)}${u.field ? ` <small>${esc(u.field)}</small>` : ""}</li>`).join("");
    app().innerHTML = `<p><a href="#${VIEW[item.kind]}">${esc(KINDS[item.kind] || item.kind)}</a></p>
      <h1>${esc(item.display)} ${chip(item.state)}</h1><p><code>${esc(item.id)}</code> ${item.tags.map(t => `<span class="chip">${esc(t)}</span>`).join(" ")}</p>
      ${item.reasons.map(r => `<p class="stamp stale">${esc(r)}</p>`).join("")}
      ${item.fix ? `<p>${item.kind === "music" ? "Regenerate" : "Make it"} <code>${esc(item.fix)}</code> <button class="copy" data-copy="${esc(item.fix)}" type="button">Copy</button></p>` : ""}
      ${item.regen ? `<p>Force regenerate <code>${esc(item.regen)}</code> <button class="copy" data-copy="${esc(item.regen)}" type="button">Copy</button></p>`
        : `<p class="controls">No command is known that regenerates this ${esc(item.kind)}${item.kind === "world" ? ": a world is authored, or made by its map generator" : ""}.</p>`}
      ${media(item)}
      ${item.kind === "music" ? musicReviews(item) : ""}
      ${scoreBox(item)}
      ${scoreHistory(item)}
      ${item.kind === "world" ? `<section class="box">${details(item)}</section>` : ""}
      <div class="cols">
        <section class="box"><h2>Source</h2>${item.sources.length ? item.sources.map(p => `<p>${source(p)}</p>`).join("") : '<p class="empty">No source is known.</p>'}</section>
        <section class="box"><h2>Files</h2>${item.files.length ? item.files.map(f => `<p><a href="${esc(f.href)}"><code>${esc(f.path)}</code></a> <small>${esc(Math.round(f.bytes / 1024))} KiB</small></p>`).join("") : '<p class="empty">Not generated.</p>'}</section>
      </div>
      ${item.kind === "sfx" ? `<section class="box"><h2>Characters (${(item.characters || []).length})</h2>${(item.characters || []).length
        ? `<p>${item.characters.map(key => `<a href="#character/${encodeURIComponent(key)}">${esc(C.inventory.identities?.[key]?.display || key)}</a>`).join(" · ")}</p>`
        : '<p class="empty">No character\'s content or script names this sound.</p>'}</section>` : ""}
      ${item.breakable_assets?.length ? `<section class="box"><h2>Breakable art</h2><p>${item.breakable_assets.map(asset =>
        `<a href="#asset/${encodeURIComponent(asset.id)}">${esc(asset.display)}</a>`).join(" · ")}</p></section>` : ""}
      <section class="box"><h2>Used by (${item.uses.length})</h2>${usedBy ? `<ul>${usedBy}</ul>` : '<p class="empty">No use found in game text or worlds.</p>'}</section>
      ${item.related.length ? `<section class="box"><h2>Related</h2><p>${item.related.map(r => itemLink(r, r)).join(" · ")}</p></section>` : ""}
      ${(() => { const d = item.kind === "world" ? "" : details(item); return d ? `<section class="box">${d}</section>` : ""; })()}
      ${item.kind === "music" ? "" : R().section(item.id, {kind: item.kind, audio: item.media?.type === "audio" ? item.media.href : null,
        parts: item.kind === "world" ? (item.details.rooms || []).map(room => room.id) : [], partLabel: "Room"})}`;
    R().wire();
    wireMusicReviews();
    app().querySelectorAll("[data-edit-music]").forEach(button => button.onclick = () =>
      window.AssetEdits.music(item.id, button.dataset.editMusic, result => {
        for (const room of item.details.rooms) {
          if (Object.hasOwn(result.levels, room.id)) Object.assign(room, result.levels[room.id]);
        }
        item.related = [...new Set(item.details.rooms.flatMap(room =>
          [room.music_track, room.fight_music_track].filter(Boolean).map(track => "music:" + track)))].sort();
        if (location.hash === "#item/" + encodeURIComponent(item.id) && app().querySelector("[data-edit-music]")) detail(item.id);
      }));
    if (item.kind === "world") {
      wireMap(item, roomId);
      const sounds = roomId && document.getElementById(roomAnchor(roomId) + "-breakables");
      if (sounds) sounds.open = true;
    }
    sync();
  }

  window.AssetItems = {overview, list, detail, breakableSounds, heard, KINDS, VIEW};
})();
