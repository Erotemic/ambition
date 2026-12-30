/* Character identity comes from the packs' catalogs: the prepared export
   where it exists, each pack's authored rows otherwise (`asset_index/cast.py`).
   The same facts answer `scripts/asset_inspector.py characters`. */
(function () {
  "use strict";
  const C = window.ART_CATALOG;
  if (!C) return;
  const I = C.inventory;
  const esc = value => String(value ?? "").replace(/[&<>"']/g, c => ({"&":"&amp;","<":"&lt;",">":"&gt;",'"':"&quot;","'":"&#39;"})[c]);
  const enc = encodeURIComponent;
  const defaultFilters = {family: "", lineage: "", attention: "", view: "", sort: "added-newest", tier: "", role: "", history: "", pack: ""};
  const filters = {...defaultFilters};
  const badge = (text, warn = false) => `<span class="chip ${warn ? 'c-warn' : 'c-info'}">${esc(text)}</span>`;
  const characterLink = (key, label) => `<a href="#character/${enc(key)}">${esc(label || I.identities[key]?.display || key)}</a>`;
  const unitLink = unit => `<a href="#inventory/unit/${enc(unit.id)}">${esc(unit.id)}</a>`;
  const unitsFor = actor => actor.units.map(id => I.units[id]).filter(Boolean);
  const assetsFor = actor => unitsFor(actor).flatMap(unit => (unit.assets || []).map(id => C.assetDetails[id]))
    .filter(asset => asset?.identities?.includes(actor.key))
    .map(asset => ({...asset, cover: actor.preview?.asset === asset.id ? actor.preview.cover : asset.cover, preview_row: actor.catalog.rest_row}));
  const lineagesFor = actor => actor.lineages || [];
  const lineageRecord = id => C.lineages?.[id] || I.lineages[id] || {name: id};
  function lineageChain(id) {
    const result = [], seen = new Set();
    while (id && !seen.has(id)) { seen.add(id); result.unshift(id); id = lineageRecord(id).continues; }
    return result;
  }
  function lineageSections(actor) {
    const chains = lineagesFor(actor).map(lineageChain);
    const origins = [...new Set(chains.flatMap(path => path.flatMap(id => lineageRecord(id).split_from || [])))];
    return {chains, origins};
  }
  const historyCounts = new Map(); // Compatibility with indexes built before history_count.
  function lineageItemCount(actor) {
    if (Number.isInteger(actor.history_count)) return actor.history_count;
    if (!historyCounts.has(actor.key)) {
      const {chains, origins} = lineageSections(actor);
      const records = [...new Set([...chains.flat(), ...origins])].map(lineageRecord);
      historyCounts.set(actor.key, window.ArtLineage.items({
        eras: records.flatMap(record => record.eras || []),
        tracks: records.flatMap(record => record.tracks || []),
      }).length);
    }
    return historyCounts.get(actor.key);
  }
  const familiesFor = actor => I.identities[actor.key].art_families;
  const gapsFor = actor => actor.coverage_gaps;
  // A review can name an action or a published animation row.
  const animations = actor => [...new Set([...actor.coverage.map(row => row.action), ...assetsFor(actor).flatMap(asset => (asset.layout?.rows || []).map(row => row.name))])].sort();
  const importance = actor => actor.catalog.cast?.importance || 'Unclassified';
  const rankedTiers = ['Primary', 'Secondary', 'Tertiary', 'Background'];
  const importanceLevels = [...rankedTiers, 'Unclassified'];
  function matchesTier(actor) {
    if (!filters.tier) return true;
    const [mode, selected] = filters.tier.split(':');
    const tier = importance(actor);
    if (mode === 'exact') return tier === selected;
    const rank = rankedTiers.indexOf(tier);
    const boundary = rankedTiers.indexOf(selected);
    return rank >= 0 && (mode === 'above' ? rank <= boundary : rank >= boundary);
  }
  const hasBossTag = actor => (actor.catalog.tags || []).includes('boss');
  function rolesFor(actor) {
    const roles = actor.catalog.cast?.roles || {};
    return hasBossTag(actor) && !roles.encounter?.length ? {...roles, encounter: ['boss']} : roles;
  }
  const roleKey = (group, role) => JSON.stringify([group, role]);
  const roleLabel = role => role.replace(/[-_]+/g, ' ').replace(/\b[a-z]/g, letter => letter.toUpperCase());
  function matchesRole(actor, roles) {
    if (!filters.role) return true;
    if (filters.role === 'other-characters') {
      return !hasBossTag(actor) && !(roles.encounter || []).some(role => ['boss', 'mini-boss', 'miniboss'].includes(role));
    }
    return Object.entries(roles).some(([group, labels]) => labels.some(label => roleKey(group, label) === filters.role));
  }
  function castBadges(actor) {
    const level = importance(actor);
    const roles = Object.entries(rolesFor(actor)).flatMap(([group, labels]) => labels.map(label =>
      `<span class="chip" title="${esc(roleLabel(group))}">${esc(roleLabel(label))}</span>`));
    return [level !== 'Unclassified' ? badge(level) : '', ...roles].filter(Boolean).join(' ');
  }
  const needsArt = actor => I.identities[actor.key].needs_art;
  const table = (heads, rows) => `<div class="tablebox"><table><thead><tr>${heads.map(h => `<th>${esc(h)}</th>`).join('')}</tr></thead><tbody>${rows.map(row => `<tr>${row.map(cell => `<td>${cell}</td>`).join('')}</tr>`).join('')}</tbody></table></div>`;

  const dateValue = value => Number.isFinite(Date.parse(value)) ? Date.parse(value) : null;
  const dateLabel = value => dateValue(value) === null ? 'Unknown' : new Date(value).toISOString().slice(0, 10);
  const addedLabel = actor => (actor.added_at_evidence === 'epoch-snapshot' ? 'On or before ' : '') + dateLabel(actor.added_at);
  const generationLabel = actor => dateLabel(actor.generated_at) + (actor.generated_at_evidence === 'file-mtime' ? ' (file date)' : '');
  const byName = (a, b) => a.display.localeCompare(b.display) || a.key.localeCompare(b.key);
  function compare(a, b, groupDates) {
    if (!filters.sort) return byName(a, b);
    if (filters.sort === 'modified') {
      const latest = actor => groupDates ? groupDates.get(actor.key) : actor;
      return window.ArtRecency.newest(latest(a), latest(b)) || byName(a, b);
    }
    const field = filters.sort.startsWith('added') ? 'added_at' : 'generated_at';
    const value = actor => dateValue(groupDates && field === 'generated_at' ? groupDates.get(actor.key)?.generated_at : actor[field]);
    const left = value(a), right = value(b);
    if (left === null || right === null) return (left === null) - (right === null) || byName(a, b);
    return (left - right) * (filters.sort.endsWith('oldest') ? 1 : -1) || byName(a, b);
  }

  function card(actor) {
    const gaps = gapsFor(actor), history = lineageItemCount(actor);
    const lineages = lineagesFor(actor).map(id => I.lineages[id]?.name || id);
    const labels = castBadges(actor);
    return `<a class="card character-card" data-character="${esc(actor.key)}" href="#character/${enc(actor.key)}">
      <div class="img checker">${window.ArtCatalog.previews() ? actor.cover ? `<span class="character-preview" data-cover-src="${esc(actor.cover)}" data-cover-alt="${esc(actor.display)}"></span>` : '<span class="empty">No published preview</span>' : ''}</div>
      <div class="meta"><div class="nm">${esc(actor.display)}</div><code>${esc(actor.id)}</code>
        ${labels ? `<div class="sub">${labels}</div>` : ''}
        <div class="sub">${familiesFor(actor).map(name => badge(name)).join(' ')}${actor.relations.form_of ? badge('form') : actor.relations.part_of ? badge('part') : ''}
          ${history ? badge(history + ' lineage items') : ''}
          ${needsArt(actor) ? badge('Needs generation', true) : ''}${gaps.length ? badge('Check ' + gaps.join(', '), true) : ''}
          ${window.AssetReviews.chip(window.AssetReviews.latest(actor.key))}</div>
        ${filters.sort ? `<div class="sub">${filters.sort === 'modified' ? 'Modified ' + window.ArtRecency.date(actor) : filters.sort.startsWith('added') ? 'Added to game: ' + addedLabel(actor) : 'Art generated: ' + generationLabel(actor)}</div>` : ''}
        <span class="character-lineage-label">${esc(lineages.length ? lineages.join(' · ') : 'Lineage unknown')}</span>
      </div></a>`;
  }

  function roster() {
    const actors = Object.values(I.identities).filter(a => !a.asset_kind || a.asset_kind === "characters").sort((a, b) => compare(a, b));
    const query = document.getElementById('q').value.trim().toLowerCase();
    const roles = new Map(actors.map(actor => [actor.key, rolesFor(actor)]));
    const packOf = actor => actor.owner?.pack || actor.provider;
    const shown = actors.filter(actor => (!filters.pack || packOf(actor) === filters.pack) && matchesTier(actor)
      && matchesRole(actor, roles.get(actor.key)) && (!filters.family || familiesFor(actor).includes(filters.family)) &&
      (!filters.lineage || lineagesFor(actor).includes(filters.lineage)) &&
      (filters.history === '' || lineageItemCount(actor) > Number(filters.history)) &&
      (!filters.attention || (filters.attention === 'generation' ? needsArt(actor) : filters.attention === 'reviews' ? window.AssetReviews.workCount(actor.key) : gapsFor(actor).length)) &&
      JSON.stringify([actor.display, actor.key, actor.catalog.tags, actor.relations, familiesFor(actor), importance(actor),
        Object.entries(roles.get(actor.key)).flatMap(([group, labels]) => [roleLabel(group), ...labels.map(roleLabel)]),
        lineagesFor(actor).map(id => [id, I.lineages[id]?.name])]).toLowerCase().includes(query));
    const matched = new Set(shown.map(actor => actor.key));
    const newest = filters.sort === 'modified' ? window.ArtRecency.newest
      : (a, b) => (dateValue(b.generated_at) ?? -Infinity) - (dateValue(a.generated_at) ?? -Infinity);
    const groupDates = new Map(I.character_groups.map(group =>
      [group.root, group.members.map(key => I.identities[key]).sort(newest)[0]]));
    const groups = I.character_groups.filter(group => group.members.some(key => matched.has(key)))
      .sort((a, b) => compare(I.identities[a.root], I.identities[b.root], groupDates));
    const filteringCast = Boolean(filters.tier || filters.role);
    const grouped = group => {
      const children = group.members.filter(key => key !== group.root && (!filteringCast || matched.has(key)))
        .sort((a, b) => compare(I.identities[a], I.identities[b]));
      const root = I.identities[group.root];
      if (!matchesTier(root)) return children.map(key => card(I.identities[key])).join('');
      const work = group.members.reduce((sum, key) => sum + window.AssetReviews.workCount(key), 0);
      const open = query || filters.attention || (filteringCast && !matched.has(group.root));
      const latest = groupDates.get(group.root);
      return `<article class="character-group" data-character-root="${esc(group.root)}">${card({...root, modified: latest?.modified, generated_at: latest?.generated_at, generated_at_evidence: latest?.generated_at_evidence})}
        ${children.length ? `<details class="character-variants"${open ? ' open' : ''}><summary>${children.length} forms and parts${work ? ` · ${work} reviews need work` : ''}</summary>
          <div class="character-children">${children.map(key => card(I.identities[key])).join('')}</div></details>` : ''}</article>`;
    };
    function select(name, label, values) {
      return `<label>${label} <select data-character-filter="${name}"><option value="">${name === 'view' ? 'Characters with forms and parts' : name === 'sort' ? 'Name (A–Z)' : 'All'}</option>${values.map(([value, text]) => `<option value="${esc(value)}"${filters[name] === value ? ' selected' : ''}>${esc(text)}</option>`).join('')}</select></label>`;
    }
    const tierOption = (value, label) => `<option value="${esc(value)}"${filters.tier === value ? ' selected' : ''}>${esc(label)}</option>`;
    const tierSelect = `<label for="character-tier-filter">Tier</label><select id="character-tier-filter" data-character-filter="tier">
      ${tierOption('', 'All tiers')}
      <optgroup label="Exact tier">${importanceLevels.map(tier => tierOption(`exact:${tier}`, tier)).join('')}</optgroup>
      <optgroup label="At or above">${rankedTiers.map(tier => tierOption(`above:${tier}`, `${tier} or higher`)).join('')}</optgroup>
      <optgroup label="At or below">${rankedTiers.map(tier => tierOption(`below:${tier}`, `${tier} or lower`)).join('')}</optgroup>
    </select>`;
    const roleOptions = new Map();
    for (const entries of roles.values()) {
      for (const [group, labels] of Object.entries(entries)) {
        if (!roleOptions.has(group)) roleOptions.set(group, new Set());
        for (const role of labels) roleOptions.get(group).add(role);
      }
    }
    const roleOption = (value, text) => `<option value="${esc(value)}"${filters.role === value ? ' selected' : ''}>${esc(text)}</option>`;
    const roleSelect = `<label>Role <select data-character-filter="role">
      ${roleOption('', 'All')}${roleOption('other-characters', 'Exclude bosses')}
      ${[...roleOptions.keys()].sort().filter(group => roleOptions.get(group).size).map(group =>
        `<optgroup label="${esc(roleLabel(group))}">${[...roleOptions.get(group)].sort().map(role => roleOption(roleKey(group, role), roleLabel(role))).join('')}</optgroup>`).join('')}
      </select></label>`;
    if (filters.view === 'designs') return designs();
    const scope = I.discovery?.scope;
    const scopeLine = scope ? `Scope: ${esc(scope.scope)} — ${scope.packs.map(p => esc(p.pack) + (p.state === 'available' ? '' : ` (${esc(p.state)})`)).join(', ')}${scope.complete ? '' : '. Some packs did not read: their characters are missing here, not absent from the game.'}` : '';
    return `<h1>Characters</h1><p class="lede">${scope ? `The characters of ${scope.scope === 'hosted' ? 'every game the hub installs' : 'the selected pack'}, with each pack's own rows.` : `The current ${esc(I.profile.provider || 'game')} character and boss roster.`} Forms and parts are under their character. Each entry has a detail page. Shared ancestry does not merge distinct characters.</p>
      ${scopeLine ? `<p class="sub">${scopeLine}</p>` : ''}
      <div class="controls character-controls">
        ${select('sort', 'Sort by', [['modified', 'Recently modified'], ['added-newest', 'Added to game (newest first)'], ['added-oldest', 'Added to game (oldest first)'], ['generated-newest', 'Art generated (newest first)'], ['generated-oldest', 'Art generated (oldest first)']])}
        ${select('view', 'Show', [['entries', 'All entries'], ['designs', 'Designs no character selects']])}
        ${select('pack', 'Pack', [...new Set(actors.map(packOf))].sort().map(name => [name, name]))}
        ${tierSelect}
        ${roleSelect}
        ${select('family', 'Art family', [...new Set(actors.flatMap(familiesFor))].sort().map(name => [name, name]))}
        ${select('lineage', 'Lineage', [...new Set(actors.flatMap(lineagesFor))].sort().map(id => [id, I.lineages[id]?.name || id]))}
        <label title="Count distinct recorded looks, including earlier lineage branches. Excludes the current published preview.">Lineage items &gt; <input type="number" min="0" step="1" placeholder="Any" aria-label="Lineage item threshold" data-character-filter="history" value="${esc(filters.history)}"></label>
        ${select('attention', 'Art status', [['generation', 'Needs generation'], ['coverage', 'Animation gaps'], ['reviews', 'Reviews that need work']])}
        <button id="clear-character-filters" type="button">Clear filters</button>
      </div><p id="character-count">${filters.view ? `${shown.length} of ${actors.length} entries` : `${groups.length} of ${I.character_groups.length} characters · ${actors.length} entries`}</p>
      ${I.profile.state !== 'available' ? '<p class="empty">The prepared game catalog is unavailable: entries show their authored catalog rows only, without animation coverage. Rebuild the inspector with its content inspection binary.</p>' : ''}
      ${filters.sort ? '<p class="sub">Added dates use the first catalog entry in the active or archived Git history. A date from an import gives the latest possible addition date. Generation dates use render receipts, or published image file dates when receipts are absent. Copying or restoring files can change file dates. Unknown dates sort last. Groups use their main character’s added date and the latest art date across their forms and parts.</p>' : ''}
      ${shown.length ? `<div class="grid characters-grid">${filters.view ? shown.map(card).join('') : groups.map(grouped).join('')}</div>` : '<p class="empty">No characters match these filters.</p>'}`;
  }

  function designs() {
    const found = I.discovery || {designs: [], buckets: {}, drafts: []};
    const groups = Object.entries(found.buckets).map(([bucket, label]) => [bucket, label, found.designs.filter(d => d.bucket === bucket)]);
    const evidence = d => d.evidence.map(e => esc(Object.entries(e).filter(([k]) => k !== 'kind').map(([k, v]) => `${k} ${Array.isArray(v) ? v.join(', ') : v}`).join('; ')) + ` <span class="sub">[${esc(e.kind)}]</span>`).join('<br>');
    return `<h1>Designs no character selects</h1><p class="lede">Renderer character products that no catalog row in this scope selects, grouped by the evidence their sources declare. An unused design is an ordinary state; these are not catalog entries.
      The command line gives the same answer: <code>python3 scripts/asset_inspector.py characters list --where unconnected</code>.</p>
      <p><a href="#characters" id="back-to-roster">← Characters</a></p>
      ${groups.map(([bucket, label, rows]) => `<section class="box"><h2>${esc(bucket)} (${rows.length})</h2><p class="sub">${esc(label)}</p>
        ${rows.length ? table(['Design', 'Intent', 'Publication', 'Evidence', 'Next'], rows.map(d => [`<code>${esc(d.target)}</code>${d.source ? `<br><span class="sub">${esc(d.source)}</span>` : ''}`,
          esc(d.intent), d.published === null ? 'unknown' : d.published ? 'selected' : 'not selected', evidence(d), (d.next || []).map(step => `<code>${esc(step)}</code>`).join('<br>')])) : '<p class="empty">None.</p>'}</section>`).join('')}
      ${found.drafts.length ? `<section class="box"><h2>Unmerged drafts (${found.drafts.length})</h2>${table(['Draft', 'Id', 'Its art is selected by'], found.drafts.map(d => [esc(d.source), esc(d.id), esc((d.manifest_selected_by || []).join(', ') || 'nobody')]))}</section>` : ''}`;
  }

  function owner(actor) {
    const d = actor.discovery;
    if (!d) return '';
    const uses = d.uses.length ? d.uses.map(u => `${esc(u.room || u.source)} <span class="sub">(${esc(u.entity || u.kind)})</span>`).join(' · ') : 'None outside the Hall in the sources read.';
    const hall = d.hall;
    return `<section class="box" id="character-owner"><h2>Owner, uses and the Hall</h2><dl class="kv">
      <dt>Declared by</dt><dd>${esc(d.provider || 'standalone')} provider · pack <code>${esc(d.pack)}</code> · namespace <code>${esc(d.namespace)}</code>${actor.evidence === 'authored' ? ' ' + badge('authored row', true) : ''}</dd>
      <dt>Source</dt><dd><code>${esc(d.source)}</code></dd>
      <dt>Selected art</dt><dd><code>${esc(d.art.manifest || 'none')}</code> · ${esc(d.art.state)}${d.art.producer ? ` · made by <code>${esc(d.art.producer)}</code>` : ''}</dd>
      <dt>Known uses</dt><dd>${uses}</dd>
      <dt>Hall</dt><dd>${esc(hall.state)}${hall.reason ? ` (${esc(hall.reason)})` : ''}${hall.seats?.length ? ' · ' + hall.seats.map(esc).join(', ') : ''}${hall.next ? `<br><code>${esc(hall.next)}</code>` : ''}</dd>
      <dt>Construction</dt><dd>${d.construction.facts.map(esc).join(' ')}<br><span class="sub">Unknown: ${esc(d.construction.unknown)}. Check: <code>${esc(d.construction.check)}</code></span></dd>
      </dl></section>`;
  }

  function relations(actor) {
    const rows = [];
    for (const [field, label] of [['form_of', 'Form of'], ['part_of', 'Part of'], ['derived_from', 'Derived from']]) {
      const parent = actor.relations[field];
      if (parent) rows.push([label, actor.provider + ':' + parent]);
    }
    for (const other of Object.values(I.identities)) {
      if (other.provider !== actor.provider) continue;
      for (const [field, label] of [['form_of', 'Form'], ['part_of', 'Part'], ['derived_from', 'Derived character']]) {
        if (other.relations[field] === actor.id) rows.push([label, other.key]);
      }
    }
    return rows.length ? `<dl class="kv">${rows.map(([label, key]) => `<dt>${label}</dt><dd>${I.identities[key] ? characterLink(key) : esc(key)}</dd>`).join('')}</dl>` : '<p class="empty">No forms, parts, or derivations are declared.</p>';
  }

  function lineage(actor) {
    const ids = lineagesFor(actor), assets = assetsFor(actor);
    const current = assets[0] ? {...assets[0], display: actor.display} : {id: '', display: actor.display, identities: [actor.key]};
    const record = lineageRecord;
    const {chains, origins} = lineageSections(actor);
    const relatives = Object.values(I.identities).filter(other => other.key !== actor.key &&
      !other.relations.part_of && !other.relations.form_of &&
      lineagesFor(other).some(id => lineageChain(id).some(branch => (record(branch).split_from || []).some(origin => origins.includes(origin)))));
    const ancestry = origins.length ? `<section class="box shared-origin"><h2>Shared origin</h2>
      <p>This character split from an earlier design.${relatives.length ? ` Related characters: ${relatives.map(other => characterLink(other.key)).join(' · ')}.` : ''}</p>
      ${origins.map(id => window.ArtLineage.render({...record(id), lineage: id}, null)).join('')}</section>` : '';
    if (!ids.length) return `<div id="character-lineage">${window.ArtLineage.render({name: actor.display, eras: [], tracks: []}, current)}</div>`;
    return `<div id="character-lineage">${ids.map((id, index) => {
      const path = chains[index].map(record), leaf = record(id);
      return window.ArtLineage.render({...leaf, lineage: id,
        eras: path.flatMap(item => item.eras || []), tracks: path.flatMap(item => item.tracks || []),
        maintained: path.flatMap(item => item.maintained || [])}, current);
    }).join('')}${ancestry}</div>`;
  }

  // The sound effects its content and scripts name for it (`asset_index/character_sounds.py`).
  const FIELD = {hit_sfx: 'hit', sfx: 'sound', death_sound: 'death', script: 'script', voice: 'voice'};
  const editorLink = (path, line, text) => `<a href="${esc(C.repo_abs ? `vscode://file/${C.repo_abs}/${path}:${line}` : `${C.repo_href}/${path}`)}" title="Open ${esc(path)}:${line} in the editor"><code>${esc(text)}</code></a>`;
  // One line for each file and field: `boss_profiles.ron:1720, 1724 · cue`.
  function placeLines(places) {
    const groups = new Map();
    for (const place of places) {
      const key = [place.path, place.field || '', place.borrowed || ''].join('|');
      if (!groups.has(key)) groups.set(key, {...place, lines: []});
      groups.get(key).lines.push(place.line);
    }
    return [...groups.values()].map(group => {
      const shown = group.lines.slice(0, 6).map((line, index) => editorLink(group.path, line, index ? String(line) : `${group.path.split('/').pop()}:${line}`)).join(', ');
      const more = group.lines.length > 6 ? ` and ${group.lines.length - 6} more` : '';
      const field = FIELD[group.field] || group.field || '';
      return `${shown}${more}${field ? ` · ${esc(field)}` : ''}${group.borrowed ? ` · borrowed from ${esc(group.borrowed)}` : ''}`;
    }).join('<br>');
  }
  function sounds(actor) {
    if (!actor.sounds) return '<p class="empty">Rebuild the inspector to list the sounds of this character.</p>';
    if (!actor.sounds.length) return '<p class="empty">No content or script names a sound for this character.</p>';
    const rows = actor.sounds.map(({sound, places, procedural}) => {
      const item = C.items[sound];
      const play = item?.media?.type === 'audio' ? `<button type="button" class="ghost" data-play="${esc(sound)}" title="Play ${esc(item.display)}">▶</button>` : '';
      const state = item && item.state !== 'present' ? ` ${badge(item.state, true)}` : '';
      const name = item ? `<a href="#item/${enc(sound)}">${esc(sound.slice(4))}</a>` : `<code>${esc(sound.slice(4))}</code>`;
      const made = procedural ? ` <span title="${esc(procedural)}">· procedural, synthesized at run time</span>` : '';
      return `<tr><td>${play}</td><td>${name}${state}${made}</td><td>${placeLines(places)}</td></tr>`;
    }).join('');
    return `<table class="tbl"><thead><tr><th></th><th>Sound</th><th>Named in</th></tr></thead><tbody>${rows}</tbody></table>`;
  }

  function transformGifs(actor, asset) {
    const relatedForm = actor.relations?.form_of || Object.values(I.identities).some(row =>
      row.provider === actor.provider && row.relations?.form_of === actor.id);
    const transform = asset?.layout?.rows?.some(row => ["transform", "grow"].includes(row.name) && row.frames > 1);
    if (!window.AssetEdits.served || !(relatedForm || transform)) return "";
    return `<details id="transform-gifs" data-character="${esc(actor.key)}"><summary>Transform GIFs</summary>
      <div class="controls" hidden></div>
      <p role="status"></p>
      <div class="transform-gif-preview"></div>
    </details>`;
  }

  function wireTransformGifs(actor) {
    const panel = document.getElementById("transform-gifs");
    if (!panel) return;
    const status = panel.querySelector("[role=status]");
    const preview = panel.querySelector(".transform-gif-preview");
    const controls = panel.querySelector(".controls");
    const character = new URLSearchParams({character: actor.key});
    let loaded = false;
    panel.addEventListener("toggle", async () => {
      if (!panel.open || loaded) return;
      loaded = true;
      status.textContent = "Finding published transform clips…";
      try {
        const response = await fetch(`/api/transform-gifs?${character}`);
        const data = await response.json();
        if (!response.ok) throw new Error(data.error);
        if (!data.options.length) {
          status.textContent = "No published transform clips are available.";
          return;
        }
        status.textContent = "";
        const formPicker = data.options.length > 1
          ? `<label>Forms <select>${data.options.map((option, i) =>
            `<option value="${i}">${esc(option.label)}</option>`).join("")}</select></label>`
          : `<span>${esc(data.options[0].label)}</span>`;
        controls.innerHTML = `${formPicker}
          <button type="button">Preview GIF</button><a download>Download GIF</a>`;
        controls.hidden = false;
        const select = controls.querySelector("select");
        const download = controls.querySelector("a");
        const selected = () => data.options[Number(select?.value || 0)];
        function selectGif() {
          const option = selected();
          download.href = `/api/transform-gif?${new URLSearchParams({character: actor.key, form: option.form})}`;
          download.download = option.filename;
          preview.replaceChildren();
          status.textContent = "";
        }
        if (select) select.onchange = selectGif;
        selectGif();
        controls.querySelector("button").onclick = () => {
          const image = new Image();
          image.alt = selected().label;
          image.onload = () => {
            if (preview.contains(image)) status.textContent = "Right-click the GIF to save it.";
          };
          image.onerror = () => {
            if (preview.contains(image)) {
              preview.replaceChildren();
              status.textContent = "Could not generate the GIF. Check that both sheets are published and refresh the index.";
            }
          };
          status.textContent = "Generating GIF…";
          preview.replaceChildren(image);
          image.src = download.href;
        };
      } catch (error) {
        loaded = false;
        status.textContent = error.message || "Could not load transform GIFs.";
      }
    });
  }

  function detail(actor, ui) {
    const units = unitsFor(actor), assets = assetsFor(actor), selected = assets[0];
    const descriptions = [...new Set([actor.catalog.gameplay_description, actor.catalog.authoring_description, selected?.description].filter(text => typeof text === 'string' && text.trim()))];
    const sameArt = actor.catalog.manifest ? Object.values(I.identities).filter(other => other.key !== actor.key && other.catalog.manifest === actor.catalog.manifest) : [];
    const coverage = actor.coverage.map(row => [esc(row.action), esc(row.tier), badge(row.resolution.state, !row.valid || !['direct', 'alias'].includes(row.resolution.state)),
      esc(row.resolution.row || 'none'), row.source_available === null ? 'unknown' : String(row.source_available), row.profile_selected === null ? 'unknown' : String(row.profile_selected), row.valid ? 'valid' : 'missing or invalid']);
    return `<div class="detail character-detail"><p><a href="#characters">← Characters</a></p>
      <h1>${esc(actor.display)}</h1><p class="lede"><code>${esc(actor.key)}</code> ${familiesFor(actor).map(name => badge(name)).join(' ')}</p>
      ${descriptions.map(text => `<p class="lede">${esc(text)}</p>`).join('')}
      <div class="chips">${castBadges(actor)} ${(actor.catalog.tags || []).map(tag => `<span>${esc(tag)}</span>`).join('')}
        ${window.AssetEdits.served ? '<button type="button" id="edit-character-cast">Edit cast</button>' : ''}</div>
      <p class="controls"><a href="#character-lineage" data-jump="character-lineage">Character lineage</a><a href="#asset-reviews" data-jump="asset-reviews">Reviews</a><a href="#character-coverage" data-jump="character-coverage">Animation coverage</a><a href="#character-sounds" data-jump="character-sounds">Sounds</a><a href="#character-products" data-jump="character-products">Art and generation</a></p>
      <div id="character-reference">${selected ? ui.referenceBox(selected) : ''}</div>
      ${sameArt.length ? `<p>Entries using the same art: ${sameArt.map(other => characterLink(other.key)).join(' · ')}</p>` : ''}
      <dl class="kv"><dt>Added to game</dt><dd>${esc(addedLabel(actor))}${actor.added_at_commit ? ` · <code title="${esc(actor.added_at_commit)}">${esc(actor.added_at_commit.slice(0, 9))}</code>` : ''}</dd><dt>Art generated</dt><dd>${esc(generationLabel(actor))}</dd></dl>
      ${owner(actor)}
      <section class="box"><h2>Forms, parts, and derivations</h2>${relations(actor)}${transformGifs(actor, selected)}</section>
      ${lineage(actor)}
      ${window.AssetReviews.section(actor.key, {kind: 'character', parts: animations(actor), partLabel: 'Animation'})}
      <section class="box" id="character-products"><h2>Current character art</h2>
        <p>Manifest: <code>${esc(actor.catalog.manifest || 'Not declared')}</code></p>
        ${assets.length > 1 ? `<label>Published sheet <select id="character-art">${assets.map(asset => `<option value="${esc(asset.id)}">${esc(asset.art_label || asset.name)}</option>`).join('')}</select></label>` : ''}
        ${units.map(unit => `<p>${unitLink(unit)} ${badge(unit.status.state, needsArt(actor))} · ${esc(unit.game_use)}<br><code>${esc(unit.repair)}</code></p>`).join('') || '<p class="empty">No art bundle is registered for this character.</p>'}
      </section><div id="character-art-panels">${selected ? ui.assetPanels(selected, {references: false}) : '<p class="empty">No published art is available. This character remains in the roster.</p>'}</div>
      <section class="box" id="character-coverage"><h2>Animation coverage</h2>${table(['Action', 'Tier', 'Resolution', 'Row', 'Source', 'Profile', 'Runtime product'], coverage)}</section>
      <section class="box" id="character-sounds"><h2>Sounds${actor.sounds?.length ? ` (${actor.sounds.length})` : ''}</h2>${sounds(actor)}</section>
      <section class="box"><h2>Character data</h2><details><summary>Prepared catalog record</summary><pre class="evidence">${esc(JSON.stringify(actor.catalog, null, 2))}</pre></details></section></div>`;
  }

  // Native lazy loading delays a request but does not remove the image from the
  // DOM once it has been visited. Keep only a small near-viewport working set.
  // The fixed-size card slot stays in the layout, so scrolling does not jump.
  const MAX_LIVE_COVERS = 96;
  let stopPreviews = () => {};
  window.stopArtCharacterPreviews = () => stopPreviews();
  function wireRosterPreviews(app) {
    const slots = [...app.querySelectorAll('.character-preview[data-cover-src]')];
    if (!slots.length) return;
    const nearby = new Map(), live = new Map();
    let stopped = false;
    function release(slot) {
      const image = live.get(slot);
      if (!image) return;
      image.removeAttribute('src');
      image.remove();
      live.delete(slot);
    }
    function reconcile() {
      if (stopped) return;
      const middle = window.innerHeight / 2;
      // The cap also handles very large viewports or an expanded group.
      const wanted = new Set([...nearby.keys()].sort((a, b) => {
        const distance = slot => { const r = slot.getBoundingClientRect(); return Math.abs((r.top + r.bottom) / 2 - middle); };
        return distance(a) - distance(b);
      }).slice(0, MAX_LIVE_COVERS));
      for (const slot of live.keys()) if (!wanted.has(slot)) release(slot);
      for (const slot of wanted) {
        if (live.has(slot) || !slot.isConnected) continue;
        const image = document.createElement('img');
        image.alt = slot.dataset.coverAlt;
        image.decoding = 'async';
        slot.append(image);
        live.set(slot, image);
        image.src = slot.dataset.coverSrc;
      }
    }
    const observer = new IntersectionObserver(entries => {
      if (stopped) return;
      for (const entry of entries) {
        if (entry.isIntersecting && entry.target.isConnected) nearby.set(entry.target, true);
        else nearby.delete(entry.target);
      }
      reconcile();
    }, {rootMargin: '240px 0px', threshold: 0});
    for (const slot of slots) observer.observe(slot);
    // Re-prioritize when the limit is reached even if all entries remain in the
    // observer's margin. No per-scroll layout work for normal-size viewports.
    let raf = 0;
    const onScroll = () => {
      if (nearby.size <= MAX_LIVE_COVERS || raf) return;
      raf = requestAnimationFrame(() => { raf = 0; reconcile(); });
    };
    window.addEventListener('scroll', onScroll, {passive: true});
    stopPreviews = () => {
      stopped = true;
      observer.disconnect();
      window.removeEventListener('scroll', onScroll);
      if (raf) cancelAnimationFrame(raf);
      for (const slot of live.keys()) release(slot);
      nearby.clear();
      stopPreviews = () => {};
    };
  }

  window.renderArtCharacters = function (key, ui) {
    stopPreviews();
    const app = document.getElementById('app');
    if (!I) { app.innerHTML = '<p class="empty">Rebuild the inspector to read the current game catalog.</p>'; return; }
    if (I.profile.state !== 'available' && !Object.keys(I.identities).length) {
      app.innerHTML = `<h1>Characters unavailable</h1><p>The game catalog could not be read. The notice above names the problem and its fix; then run <code>./scripts/asset_inspector.py</code> again.</p>
        <p>The art itself is indexed: browse the <a href="#gallery">All images</a>, <a href="#inventory/all">Inventory</a> or <a href="#generators">Generators</a>.</p>`;
      return;
    }
    const actor = C.characterDetails[key];
    const previousGifs = app.querySelector("#transform-gifs");
    app.innerHTML = key ? actor ? detail(actor, ui) : `<h1>Character unavailable</h1><p>${esc(key)} is absent from the current catalog.</p><a href="#characters">Characters</a>` : roster();
    if (!key) wireRosterPreviews(app);
    app.querySelectorAll('[data-character-filter]').forEach(element => element.onchange = () => {
      if (element.type === 'number' && !element.checkValidity()) return;
      filters[element.dataset.characterFilter] = element.value;
      window.renderArtCharacters('', ui);
    });
    const back = document.getElementById('back-to-roster');
    if (back) back.onclick = event => { event.preventDefault(); filters.view = ''; window.renderArtCharacters('', ui); };
    const clear = document.getElementById('clear-character-filters');
    if (clear) clear.onclick = () => {
      Object.assign(filters, defaultFilters);
      document.getElementById('q').value = '';
      window.renderArtCharacters('', ui);
    };
    app.querySelectorAll('[data-jump]').forEach(element => element.onclick = event => {
      event.preventDefault(); document.getElementById(element.dataset.jump).scrollIntoView({behavior: 'smooth'});
    });
    if (actor) {
      const panel = app.querySelector("#transform-gifs");
      if (panel && previousGifs?.dataset.character === key) panel.replaceWith(previousGifs);
      else wireTransformGifs(actor);
      const edit = document.getElementById('edit-character-cast');
      if (edit) edit.onclick = () => window.AssetEdits.cast(actor.key, actor.display, importanceLevels, result => {
        actor.catalog.cast = result.cast;
        I.identities[actor.key].catalog.cast = result.cast;
        if (document.getElementById('edit-character-cast') === edit) window.renderArtCharacters(key, ui);
      });
      window.AssetReviews.wire(app);
      const assets = assetsFor(actor);
      if (assets[0]) ui.wireAnimation(assets[0]);
      const select = document.getElementById('character-art');
      if (select) select.onchange = () => {
        const asset = assets.find(item => item.id === select.value);
        document.getElementById('character-reference').innerHTML = ui.referenceBox(asset);
        document.getElementById('character-art-panels').innerHTML = ui.assetPanels(asset, {references: false});
        ui.wireAnimation(asset);
      };
    }
  };
})();
