# A shared room file, tested against today's owners

No existing level editor is designed for a human and an LLM agent to edit the same declarative source file, and none of the agent-operable options fits a Bevy game whose rooms come mostly from generators. The strongest candidate is a **room file** Ambition owns: a layered source with a shared kit of parts, stable ids and sparse per-object overrides, with LDtk, a thin web editor and agents as views or writers over it. This report treats that as one design to test, not a conclusion: the two-room study runs it against a baseline that keeps today's owners and tools (see the study section), and the decision to change room ownership belongs in the [LDtk authoring page](../planning/engine/ldtk-authoring-and-world-tools.md#decisions), on that evidence. The evidence for this comes from four directions. **Every mature engine that agents operate well (Unreal 5.8+, Unity's CLI, Godot through community MCP servers) has agents call a typed command API on a live editor, not edit scene files.** **LDtk is the hardest of the 2D editors for an external program to write.** It caches derived data in the file, allocates ids from a project counter, evaluates auto-layer rules only inside the app, and its latest release is still 1.5.3, with a uid rework deferred to a 2.0 that has no date. **Research on LLM level generation supports clear operation and parameter names, format feedback, and iterative evaluation loops; screenshot judging has weak or negative agreement with functional checks.** Relative placement is a hypothesis for Ambition to test, not a published finding. **Pipelines that mix generated and hand-made content (USD layers, Unity prefab overrides, Houdini edit nodes, Dead Cells room pools) keep hand edits safe only when the edits are sparse and keyed by stable id on top of a weaker generated base.** Positional or name-based addressing fails in every one of them. For Ambition, 450 of 618 live rooms are generator-owned and 163 are LDtk-owned (5 have neither), at map revision `dbe5729`. A hand edit to a generator room blocks its regeneration: `area create` refuses while the room differs from its record, so the author must move the edit into the script or adopt the whole room into LDtk. The room file would replace that with per-object overrides. The two-room design study is the cheapest way to find out whether that works.

## Agents edit levels through commands, and LDtk offers the fewest

Engine vendors converged on the same answer in 2026: the agent drives a running editor through a structured tool surface, and the editor validates the edit, records undo and serializes the file. **Unreal 5.8 (June 2026) ships Unreal MCP inside the editor process. It has 830 tools across 52 toolsets, but by default it exposes only three meta-tools (`list_toolsets`, `describe_toolset`, `call_tool`) to keep the agent's context small.** 5.9 Preview adds "Unreal Assistant", which runs Claude Code, Codex, Cursor or OpenCode in an editor panel ([voyager.so](https://voyager.so/blog/unreal-engine-mcp); [Epic docs](https://dev.epicgames.com/documentation/unreal-engine/unreal-mcp-in-unreal-editor)). **Unity deprecated its first-party MCP server in favour of the free Unity CLI (1.0 in November 2026), and recommends plain CLI commands because they are "faster and use fewer tokens."** Community servers are popular, with CoplayDev/unity-mcp at about 16k stars ([voyager.so](https://voyager.so/blog/unity-mcp)). Godot has no first-party agent support. The Foundation's June 2026 policy bans AI-written *engine contributions* ([Godot Foundation](https://godotengine.org/article/contribution-policy-2026/)), but **community servers such as hi-godot/godot-ai (about 4.2k stars) drive a live editor over an authenticated WebSocket**, and others make every agent edit undoable with Ctrl+Z ([godot-ai](https://github.com/hi-godot/godot-ai); [shin2344234/godot-mcp](https://github.com/shin2344234/godot-mcp)). These tools are worth studying for two lessons. Epic's documented workflow for PCG with LLMs depends on a skill doc, example graphs, a plan-first step and "small increments", because without references "the model may overcomplicate solutions or misuse nodes" ([Epic PCG + LLMs](https://dev.epicgames.com/documentation/unreal-engine/working-with-pcg-and-llms-using-unreal-mcp-in-unreal-engine)). And the risks are recurring: tool bloat, a main thread that serializes calls and blocks on modal dialogs, and unauthenticated localhost servers.

The dedicated 2D editors split sharply. **Tiled has the richest automation surface of any 2D editor**:

- an embedded JavaScript API with project-local extensions;
- headless `tiled --evaluate script.js`, which loads, modifies and saves maps through Tiled's own model and writer;
- CLI export, which still needs an X server, so the docs suggest `xvfb-run`.

([Tiled scripting](https://doc.mapeditor.org/en/stable/manual/scripting/); [Tiled export](https://doc.mapeditor.org/en/stable/manual/export/)). Its format is simple: integer object ids with `nextobjectid` and `nextlayerid` counters, plus flat typed property lists ([Tiled JSON format](https://doc.mapeditor.org/en/stable/reference/json-map-format/)). Tiled also had releases through 1.12.2 in May 2026 ([Tiled releases](https://github.com/mapeditor/tiled/releases)).

**LDtk is the opposite case.** Its JSON mixes three kinds of data, all of which an external writer has to keep consistent:

- **Authored data.**
- **Editor-internal state:** `realEditorValues`, `nextUid` and `flags`.
- **Redundant cached data:** every `__`-prefixed field and `autoLayerTiles`.

([LDtk JSON_DOC](https://raw.githubusercontent.com/deepnight/ldtk/master/docs/JSON_DOC.md)). An entity reference is a chain of four IIDs (entity, layer, level, world). Definitions take integer uids from a project-wide counter. The maintainer wrote on 2026-10-09 that reworking this counter is "the major breaking change planned for LDtk 2.0", and rejected a collision-prone alternative ([PR #1196](https://github.com/deepnight/ldtk/pull/1196)). The latest release is still 1.5.3 ([LDtk releases](https://github.com/deepnight/ldtk/releases)). LDtk has no in-editor scripting API and no headless mode. Its "custom commands" run on load or save as hooks, for example validators, and cannot change the editor's model ([LDtk 1.2.0 devlog](https://deepnight.itch.io/ldtk/devlog/471310/ldtk-120-is-out-happy-new-year)). Ogmo 3 has a plain format and a Rust crate with a round-trip test, but the project is dormant ([ogmo3](https://docs.rs/crate/ogmo3/latest)).

Small community MCP servers exist for both LDtk and Tiled. (One research note found none, but a more thorough search found at least two for LDtk and seven for Tiled, all with 0–7 stars.) Their designs are worth copying more than the servers themselves are worth adopting:

- **gazure/ldtk-mcp** has 38 tools. It recomputes pixel positions from pivots and clears `autoLayerTiles`, on the claim that LDtk rebuilds them when it reopens the file. Ambition's own Mary-O tool docs report otherwise: LDtk uses the saved cache on open and recomputes after a source edit. Ambition's 20 worlds use no auto-layers, so this does not affect the study. It cannot evaluate rules, and an edit shows in LDtk only after a reload ([gazure/ldtk-mcp](https://github.com/gazure/ldtk-mcp)).
- **starkeeptech's LDtk MCP** shows the agent a level "as a text grid" and saves atomically with a backup ([devlog](https://starkeeptech.itch.io/ldtk-mcp/devlog/1872501/let-an-ai-coding-agent-edit-your-ldtk-levels)).
- **PengLx/TiledMCP** applies writes in three steps (preview, approve, apply), guards each write with a SHA-256 compare-and-swap, and renders a pixel diff. It also checks that its output is byte-identical to Tiled 1.12.2's writer ([PengLx/TiledMCP](https://github.com/PengLx/TiledMCP)).
- **shpaker/tiled-mcp** edits through a running Tiled, with each edit one undo step and nothing written to disk until save ([shpaker/tiled-mcp](https://github.com/shpaker/tiled-mcp)).

**Every LDtk server re-implements LDtk's serializer and bookkeeping.** That is the same burden Ambition's Python generators and LDtk tools CLI already carry.

Bevy has no official editor. BSN landed in 0.19 as a Rust macro, and 0.20 lists "bring BSN to the file system" as a hot-reloadable file format still to come ([Bevy 0.20](https://bevy.org/news/bevy-0-20/)). Cart calls the editor his "next and overriding priority" and also says "You probably shouldn't trust me when I say it is close now" ([Bevy's Sixth Birthday](https://bevy.org/news/bevys-sixth-birthday/)). Jackdaw is the leading community editor, but it is 3D and "very early in development" ([Jackdaw](https://raw.githubusercontent.com/jbuehler23/jackdaw/main/README.md)). **Bevy's real asset for agents is the Bevy Remote Protocol: `bevy_brp_mcp` lets an agent launch, inspect and mutate the running game, and adds screenshots and a type guide for correct JSON shapes** ([bevy_brp_mcp](https://docs.rs/bevy_brp_mcp)). It is the only option surveyed that previews edits in the game's own renderer. The catch is that BRP edits change the running world, not saved source, so they need a write-back path.

| Surface | How an agent reads/writes | Round trip with human edits | Stable ids | Scripting / headless | Live preview in Ambition's renderer |
|---|---|---|---|---|---|
| LDtk 1.5.3 | Raw JSON; community MCP servers re-implement bookkeeping | Edits visible only on reopen; editor re-serializes the whole file | Instance `iid` GUIDs; definition uids from a counter (2.0 rework pending) | Save/load hooks only; no headless, no rule evaluation outside the app | Via the game's own hot reload (today only the primary world, per G4) |
| Tiled 1.12 | JS API, headless `--evaluate`, file-based or live-bridge MCP | Live bridge avoids file conflicts; byte-exact writer achievable | Integer ids + counters | Rich; plugins in JS/Python/C++ | No (different renderer) |
| Godot 4.6+ | Live editor via community MCP; readable `.tscn` | Editor drops comments and default values on resave | Node `unique_id`, file `uid://` | Headless `--script`, `@tool` scripts | No; needs a custom `.tscn`→Bevy pipeline |
| Unity / Unreal | First-party CLI/MCP on a live editor | Through the editor only (YAML is fragile; `.umap` is binary) | GUID + fileID / binary | Rich | No |
| Bevy (BRP, Jackdaw) | BRP mutates the running game | Runtime state only; no save-back | Entity ids are runtime | Yes (it is the game) | **Yes** |

## No editor targets a shared human-and-agent source file

The second question has a short answer: **I found no level editor, and no 2D-editor MCP integration, designed from the start for a human GUI and an LLM agent editing one shared declarative source.** Mixed-initiative design has a long research history. Morai Maker had a designer and an ML agent take turns on Mario-like levels, and a CHI 2019 follow-up studied how framing the AI as friend, collaborator, student or manager changed designers' experience ([Guzdial et al.](https://ar5iv.labs.arxiv.org/html/1901.06417)). The closest modern system is LLMaker (CoG 2024). Its level is a typed Pydantic model that the LLM changes only through function calls, and a GUI with a minimap renders it ([LLMaker](https://gallorob.github.io/projects/llmaker)). Even there, playtesters saw the wrong number of enemies, rooms created at random, and **replies claiming edits the model never made**. The engine MCP servers above are imperative remote calls onto a human editor ("create node, set property"), not a shared declarative format. A practitioner MCP server for a 2D platformer, VibeTide, uses coarse tools such as `create_level(description, difficulty)` ([AWS Builder](https://builder.aws.com/content/2ykymLJthCnUt8yzQlccaSx3bbB/i-taught-ai-agents-to-build-game-levels-so-i-dont-have-to)).

The gap is real, and Ambition's plan sits in it: a declarative room file of named parts that the agent and the human edit alike. The strongest counter-argument is that the market has not built this because a live editor with a command API is enough. Unity and Epic bet on that, and it works when the editor is the source of truth. Ambition's situation differs in two ways that matter. Most of its rooms are produced by programs that must be able to re-run (the generators). And its rendering truth lives in a Bevy game that no external editor shares. A live editor protects only the edits made inside it. A declarative source with layered ownership protects edits from every writer, generators included. (Reasoned.)

## Language models place named parts well and coordinates badly

No published study compares ASCII, JSON, code and scene graphs head to head for platformer levels. The evidence that does exist all points one way.

**Coordinates and tokens.** In Todd et al.'s Sokoban work, the LLM wrote raw ASCII grids, and tokens did not line up with grid cells ([Todd et al. 2023](https://arxiv.org/html/2302.05817v2)). Word2World concluded that "directly generating a level through a pre-trained LLM is still challenging." It needed algorithmic fix-ups (one instance of each character, padded rows), and it handled multi-tile objects such as houses poorly ([Word2World](https://arxiv.org/html/2405.06686v1)).

**Named operations, and what they are called.** ChatGPT4PCG 2 had models write `drop_block()` calls instead of grids, and found that **the name of a single parameter changed the score from 30.25 to 69.75**: `drop_block(block_type, x_position)` beat `block_position`. The winning signature still takes an absolute x position, so this supports clear parameter names and format feedback, not relative placement. Two other signatures scored zero ([ChatGPT4PCG 2](https://arxiv.org/html/2403.02610v1)). Format errors dominated: **zero-shot scored 0.16, and adding a second turn that corrected the format raised it to 46.54**, beating few-shot prompting and tree-of-thoughts. The same work also saw mode collapse, with the same structure returned over and over.

**A deterministic tool between the model and the file.** OpenGame (2026) has its agent write an ASCII layout with a legend. A tool described as "purely algorithmic... with no LLM prompts" turns it into a Phaser tilemap with auto-tiling ([OpenGame](https://arxiv.org/html/2604.18394v1)).

This matches what the team saw. Agents struggled with raw LDtk JSON (absolute pixels, uids, no semantic names) and did well with a Python vocabulary of named parts. **Name things for what they do, and put a deterministic compiler between the model and the engine format.** Relative placement ("on floor", "left of door A") and movement-aware validation are hypotheses for Ambition to test; no study here measures them.

The research is just as consistent about feedback. Todd et al. found that **models control properties visible in the text** (empty-space proportion, accuracy 1.00) **but not properties that require solving** (solution length, 0.17, which is chance) ([Todd et al.](https://arxiv.org/html/2302.05817v2)). The fix is a checker in the loop. **Word2World went from about 60% playable with a single round to 9 of 10 playable** when each round of its top-down pipeline received the previous output plus several evaluation signals, A* playability and path length among them ([Word2World](https://arxiv.org/html/2405.06686v1)). That supports iterative feedback in that pipeline, not any one signal. Vision judging is weaker:

- A CoG 2026 study found that VLM judgments of generated levels were biased in absolute terms but partly consistent with players in *relative* rankings ([CoG 2026](https://yucheon.io/assets/pdf/CoG%202026%20Paper.pdf)).
- WorldCoder-Bench reports a Kendall τ of −0.068 between screenshot-plus-VLM judgments and its functional contract scores on Three.js tasks ([WorldCoder-Bench](https://arxiv.org/html/2606.01869)).
- A learned image judge in ChatGPT4PCG was reward-hacked by prompts that had overfit it ([ChatGPT4PCG 2](https://arxiv.org/html/2403.02610v1)).

Practitioners converge on the same shape. VibeTide returns an `ascii_view`, a `preview_png`, a `play_url` and a highlighted change diff from every call. Its author still refines the levels by hand and reports that "every idea takes 30 seconds to test instead of 30 minutes" ([AWS Builder](https://builder.aws.com/content/2ykymLJthCnUt8yzQlccaSx3bbB/i-taught-ai-agents-to-build-game-levels-so-i-dont-have-to)). Because of LLMaker's phantom edits, **the tool, not the model, must report what changed**: the real post-edit diff, plus validator results, plus a render for the things validators cannot see. I found no production case study of agents authoring hundreds of shipped rooms, so Ambition would be ahead of published practice here.

## Hand edits survive regeneration only as keyed, sparse overrides on a weaker layer

Every system studied that mixes generated and hand content has the same structure: a weak generated base, plus a strong, sparse layer of human opinions that regeneration never rewrites. **USD is the cleanest model**:

- every contribution is a sparse layer of "opinions" that resolve "strongest wins";
- `over` exists to hold overrides on top of an existing composition;
- deletion is "non destructive and reversible" deactivation;
- an "edit target" names which layer a UI edit writes into.

([OpenUSD Glossary](https://openusd.org/release/glossary.html)). **Unity prefab overrides are the in-engine version.** An instance stores only the values that differ, an override "always takes precedence," and the user chooses which asset level an override is applied to ([Unity Manual](https://docs.unity.com/en-us/engine/current/manual/working-with-gameobjects/prefabs/override/prefab-instance-overrides)). Unity also deliberately does not count a prefab root's position as an override, which separates *placement* from *deviation*. Houdini offers two models ([Edit SOP](https://www.sidefx.com/docs/houdini/nodes/sop/edit.html)):

- **Edit inside the graph.** The Edit SOP stores the edit in a node and replays it on every cook, optionally as a delta against reference geometry.
- **Bake.** The output is frozen and detached from the generator, so edits survive but the generator stops.

Ambition's whole-room "adopt" is the bake model: 163 live rooms are LDtk-owned, and a hand-edited generator room cannot be regenerated until it is adopted or its edit moves into the script ([LDtk authoring](../planning/engine/ldtk-authoring-and-world-tools.md#one-owner-for-each-object)). **Dead Cells reverses the arrangement.** Hand-authored rooms tagged by purpose and exits are the units, and the generator only selects and places them against a per-biome graph, because pure procedural generation made levels "illogical, chaotic" ([deepnight.net](https://deepnight.net/tutorial/the-level-design-of-dead-cells-a-hybrid-approach/)). Generation that *references* authored chunks keeps hand edits by construction. That is the case for a shared kit of parts.

The failures are just as consistent, and all of them come from the identity scheme:

- **Positional identity breaks on insert or delete.** Unity records collection overrides "at the entry's position." After the asset's first element is deleted, an override meant for 20 lands on 30 ([Unity Manual](https://docs.unity.com/en-us/engine/current/manual/working-with-gameobjects/prefabs/override/prefab-instance-overrides)).
- **Name identity breaks on rename.** Houdini Engine's Bake Update matches GameObjects by name and warns against renaming them ([Houdini Engine outputs](https://www.sidefx.com/docs/houdini/unity/outputs.html)).
- **Random UUIDs survive both, but a generator cannot reproduce them** unless it persists them, and they duplicate on copy-paste unless the editor mints new ones on paste.

Unity handles the leftover cases sensibly: an override whose backing field disappears becomes an "unused" override that the user is offered to remove, rather than dropped silently or applied silently. Bidirectional-transformation research states the same rule formally. Boomerang's "dictionary lenses" match edited chunks back to their source "not positionally but by matching keys," because reordered output otherwise causes "lost or corrupted data" ([Bohannon et al., POPL 2008](https://www.cis.upenn.edu/~bcpierce/papers/boomerang.pdf)). The lens laws also give a test for any LDtk write-back:

- **GetPut:** exporting and then importing an unchanged file must produce no change.
- **PutGet:** re-exporting after an import must reproduce the edit.

Rule-based tiling adds one more lesson. LDtk auto-layers and Tiled Automapping both treat tiles as derived from a semantic layer ([LDtk auto-layers](https://ldtk.io/docs/general/auto-layers/); [Tiled Automapping](https://doc.mapeditor.org/en/stable/manual/automapping/)). Hand edits should therefore land on semantics (collision cells, part placements), not on derived tiles. Randomized rules need fixed seeds, or untouched content churns in every diff. Ambition's 20 worlds have no auto-layer rules and no cached auto-layer tiles (checked at `dbe5729`), so auto-layers are off this study's critical path; Mary-O has its own Python baker for its editor-art rules.

## What this means for the room file and the two-room study

The findings point to a specific format. Everything below is reasoned from the evidence above, not measured on Ambition rooms.

**Layers, from weakest to strongest:**

1. **Generated:** written only by the room's Python generator, and fully rewritten on every run.
2. **Kit references:** named parts with their own versions.
3. **Authored:** sparse records of `set`, `add` and `deactivate`, each keyed by object id.
4. **Session (optional):** unsaved previews.

**Each writer has a fixed edit target.** The generator writes only the generated layer. LDtk, the web editor and agents write the authored layer, or the kit part when the user explicitly chooses "apply to part".

**Ids:**

- Generator objects get deterministic ids derived from semantic slots (such as `street/house.west/door`), never from emit order.
- Hand-added objects get a random id minted once, and a new one on paste.
- A validator rejects duplicate ids.
- A rename is an explicit operation that rewrites both layers.
- After regeneration, an override whose target has vanished is reported as an orphan, never dropped.
- Content hashes version kit parts; they do not identify objects.

**Placement versus deviation.** Moving an instance of a part is placement data. Editing the part's insides is a deviation and should be visible as one.

**LDtk becomes a view of the room file.** Export is the lens's `get`. On save, `put` diffs the edited LDtk against the *last exported* LDtk, not against the room file. It matches entities through a room-file id stored in a declared LDtk custom field, and turns each difference into an authored override or a deactivation.

- **Why a declared field:** LDtk probably drops unknown keys when it saves. That is unverified, but it makes declared fields the safe carrier.
- **What import ignores:** the cached fields.
- **Edits with no part meaning:** a hand-painted ledge, for example, goes to a visible, countable raw-cell override layer instead of forcing a room adoption.
- **Concurrency is a three-way merge, not a hash check.** A hash of the last export does not protect the authored layer: a human can open an export, an agent can then move a prop in the room source, and the human can save a different move of the same prop without anything having re-exported. Import therefore needs the *base* (the export the human edited) and the *current source revision*. Edits to disjoint objects merge; two edits to the same field of the same object are a conflict that names both; a rejected import leaves the human's edited LDtk file untouched.

**One operation vocabulary for both editors and agents.** The thin editor and the agent should share a single set of operations: batch apply, deterministic validation that reports only *new* issues against a baseline, a text view, before and after renders, and a semantic diff that the tool computes. That is phase A5 in the existing plan, and LLMaker's phantom edits show why the diff must come from the tool. Keep the toolset small and documented with a skill file and example rooms, as Epic advises. Name parameters for what they do (ChatGPT4PCG's `x_position`). Make the main reward signal reachability under the game's real movement, with VLM judgment used only to compare before and after.

**Live preview should come from the game.** Use hot reload of the room file or a derived file, or BRP, not Godot's renderer. Today hot reload watches only the primary world (gap G4).

**Web editor or Godot.** A thin web editor over the shared room model (A2) writes the same operations as the agent. Godot would bring a mature UI and `unique_id`-tracked text scenes. It would also bring a third format, a custom exporter, and previews in a renderer the game does not use. Keep the existing evidence gate (A6) rather than decide now. Do not adopt BSN files until they exist upstream, but keep the room file a plain, deterministic serialization that could later compile to `.bsn`.

### The baseline: today's owners and tools

Every study edit must also be run without the room file: the LDtk tools' prepared edits (`--dry-run`, then `--in-place`), semantic diffs and validation against the pre-edit state, plus a small generator-side override file for the generator room. Record, for each edit, the manual steps it takes and whether it survives regeneration. The room file is worth its migration only if it beats this baseline on those two counts. The plan's A2 (read-only room model) and A3 (edits routed to existing owners) are this baseline grown up, so the comparison also decides between A2/A3 and a new source format.

### Identity must survive ordinary editor actions

Moving a prop that already has a key is the easy case. The study must also:

- add a new entity by hand in LDtk, and check it gets a new key;
- duplicate a keyed entity in LDtk, and check the copy gets a new key while the original keeps its key, its saved state and every reference to it;
- move a generated object whose runtime identity falls back to its LDtk iid (an entity with no `id` field), and check its saved state and references survive.

Today `carry_identities` (`ambition_ldtk_tools/area_authoring.py`) keeps an entity's iid across regeneration when its type and position, or its type and a spec identity field, still match, and documents what breaks when an iid changes: saved state and other rooms' references. The study should show where the room file's ids do better than that, and where they do not.

### The frontier street tests regeneration, not authoring

The generator-made street should be written as a generated layer with semantic ids. Then the study should apply realistic hand edits as authored overrides: move a prop, deactivate a lamp, repaint a ledge as a raw-cell override. After that it should change a generator parameter that adds or removes a building and regenerate. **Passing means:**

- every override whose target still exists is still applied;
- an override on the removed building appears as an orphan;
- untouched objects produce a zero-line diff, which needs fixed seeds;
- an index-based id scheme run over the same steps visibly fails, which demonstrates the positional pitfall on real data.

The street should also be exported to LDtk, edited there by hand, and imported back, with GetPut and PutGet checked automatically.

### The village room tests authoring and the two dressing systems

The hand-tuned village room has no generator layer, so it tests the authored layer, kit references and gap G2. Houses should be kit parts, and props and Scene Composer cards should be placed in the same file. If the format cannot hold a hill card and a house prop side by side, with one owner each, it does not solve G2. The study should run one human edit in LDtk and one agent edit through the operation API against the same room. It should then confirm that both land in the authored layer, that neither overwrites the other, and that the game's hot reload shows each without a rebuild. Hobford's four rooms that have drifted from their recipes are a natural regression case for whether a single file removes recipe drift.

### Questions the study must answer

The study should settle these:

- **Collision overrides.** Should they be cells, named regions, or both? How far can the raw-cell fallback grow before a room should simply leave its generator?
- **Ids for variable counts.** When a generator emits a variable number of objects, should their ids be "slot plus ordinal within slot", and does that keep the positional pitfall in a smaller form?
- **Props versus cards.** Do decorative props become cards (A0)?
- **LDtk's role.** Does LDtk stay an editing surface for all rooms, or only a collision-and-entities view?
- **Kit parts in LDtk.** How should a kit part appear in LDtk: as one entity with a `part` field, or expanded?
- **The text view.** What should an agent see: an ASCII collision grid plus a list of named parts, or something richer? What does it cost in tokens for a 618-room world?
- **Reachability.** Can the game's navigation serve as the reachability validator, or is a cheaper approximation needed?

## Conclusion

The question "should we build our own level editor?" may rest on a false premise. What Ambition most clearly lacks is not an editing UI. LDtk, a web view and agents with a CLI all exist. What it lacks is **a source of truth that more than one writer can share safely**. The evidence from other pipelines says that keyed sparse overrides on a regenerable base, with a fixed edit target for each writer and a three-way merge at import, keep hand work alive. Whether Ambition needs a new source format for that, or can get it by routing edits to today's owners, is what the baseline decides. Editors that agents operate well are interchangeable front ends over a command API. Once the room file exists, LDtk becomes one optional view, and adoption stops being the only way to protect a hand edit. The Godot-or-web decision shrinks to a UI choice that can be made on measured edit counts.

What remains uncertain is whether the hard edits can be expressed as keyed overrides. Most reconciliation trouble in the literature comes from edits that have no stable key: painted cells, reordered lists, renamed objects. Ambition's generator rooms contain plenty of these, so the frontier street is the real test. If its hand tweaks fit as id-keyed overrides plus a small raw-cell layer that the team can count, the design holds. If most of them fall into the raw-cell layer, the generators need richer semantic slots before any editor is worth building.
