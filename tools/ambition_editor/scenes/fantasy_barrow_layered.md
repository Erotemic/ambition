# Fantasy Barrows: first layered scenery studies

These offline scene recipes reference the Fantasy LDtk room layout in the
46a29038 source snapshot. They are art studies, not new runtime placement
or collision authority. Source coordinates are room-local X, negative
room-local Y, and continuous Z toward the camera. The play plane is Z=0.

- `fantasy_barrow_entrance_layered`: the existing moor entrance at the west
  foot of the King's mound. Terrain reference includes the existing 96-unit
  rise, summit, and descent, and the stone-row knoll. A continuous scenic
  entrance hillside sits behind a single continuous reference ground
  profile (flat approach, rise, summit and descent); the embedded portal
  reuses the original arch and threshold at the original fixture coordinates
  without the competing standalone mound. These are preview replacements,
  not additional geometry or a runtime substitution. Standing stones in the
  rear landscape are scenery only, not traversal destinations.
- `fantasy_barrow_family_graves_layered`: the existing descending steps,
  pit, ledge and deep passage. The solid and one-way grid rectangles are
  reconstructed from the LDtk collision cells for the preview, not exported.
- `fantasy_barrow_royal_tomb_layered`: existing arena geometry and royal
  canopy, sarcophagus and salvaged electronics. The ancient stonework and
  later scavenged technology deliberately have distinct materials.

All three recipes contain actual reusable target IDs, independent of the
legacy draw-order buckets. `reference-geometry`, `existing-fixtures` and
`play-plane` cards are visual stand-ins, not additional room placements.
Do not export them alongside existing runtime geometry or props. Existing
fixtures use uniform source-frame scaling and a bottom-center anchor, so
some differ slightly from the runtime entity's exact rectangular extent.
Not every interactable, actor, door skin or trap is reproduced; this pass
makes no story or encounter changes. Lighting is a preview study, not a
runtime lighting specification. Foreground rock shelves are visual only;
keep their upper contours out of the actual walking and platforming space.

Source-ready adapters expose the existing country burial architecture and
Barrow stonework without changing their publication recipes. The moor
standing-stone reference also uses the hill village source adapter shipped
with Hobford V1 and later. New assets live in `fantasy_barrow_layers.py`.
The full-bleed tiles and terrain reference are intentional exceptions to the
transparent-margin convention for independent silhouette cards. All other
cards are frontal elevations. Explicit support relationships use the same
physical depth, with the existing Scene Composer contact model.

Render via `python scripts/asset_inspector.py scene render
fantasy_barrow_family_graves_layered --out .agent/scene_previews/barrows`
(or substitute one of the other scene names). Continue with the Watch
Mound, Votive Mound, and connecting vaults after establishing the visual
language. Do not prescribe Bob's final confinement location in scenery art.

## V3 burial interiors

The V2 entrance is unchanged. The family graves and Royal Tomb retain all
V2 reference geometry, existing fixtures and Scout positions. The new
`fantasy_barrow_vaults.py` library adds frontal round, broad and ceremonial
arcades with truly transparent openings, sealed loculi, carved stone
memorials, candle recesses and narrow pier sconces, friezes and broken
foreground masonry. Rear wall monuments occupy Z=-410, the intermediate
arcade Z=-245, and near vaults Z=-78; foreground masonry and rock edges
occupy independent positive depths. No baked perspective or solid meshes
are used. Use the explicit support relationships for floor contacts and
wall-mounted details at the same physical depth as their wall or jamb.
Candle light is a preview-only spatial light, not a baked projected glow.
All architecture added here is scenery: it must not add collision or
compete with the original room's interactive graves and routes. The
reference geometry and fixtures are not additional export placements.

## V4 decay and interaction-plane discipline

`fantasy_barrow_decay.py` extends the V3 arcade art with actual alpha cutouts
for broken spandrels, missing frieze sections and a breached lintel. Separate
rock faces and root curtains occupy the rear elevations, with roots attached
to their supporting masonry. Settled rockfall cards sit on the rear footing
at Z=-245. The royal chamber retains its ceremonial central arch; damage is
concentrated toward the side bays. No perspective projection is baked into
these elevations, and no solid models are added.

Keep loose scenery off Z=0. At that depth only reference collision geometry,
Scout, actual passage framing, and references to authored breakables remain.
`existing-breakables` cards represent real entities already in the room
specs (family bone pile, pit ossuary and coffer, royal urns, radio and
receiver); they are NOT additional scenery placements. Their preview frames
reuse the intact breakable painters. The source adapter does not change
publication, breakage, rewards or collision behavior. `recessed-fixtures`
contains existing decorative graves, canopy, sarcophagus and inert salvage
relocated for this study onto same-depth supported rear planes. Those are
proposed replacements for their original visual-only runtime props, not new
copies. The real breakables remain at their authored XY positions and on the
play plane; preserve their identities when integrating the scene.

For runtime migration, distinguish the `object_art` calls from the
`breakable_prop` calls in the Barrows room generators in
`game/ambition_map_assets/ambition_content/generators/intro/make_specs.py`.
In particular, `salvage_parts` contains both categories: its stack, cog and
circuit are inert scenery, whereas its radio and receiver are breakables.
Do not move the latter into the background or export them as static cards.
No LDtk, map generator, physics or encounter code is changed by this study.

## V5 smaller burial chambers and service vaults

The following room-local studies follow the collision cells and fixture
positions in the 8bdbb0af Fantasy LDtk snapshot:

- `fantasy_barrow_watch_mound_layered` (`intro_barrow_watch_crypt`):
  fortified burial architecture, carved shield tablets, narrow ventilation
  apertures and heavy decorated piers. The work alcove remains free of
  added loose furnishings. The fallen doorhead and one-way corbels are
  reference geometry, not scenic substitutes for the collision map.
- `fantasy_barrow_votive_mound_layered` (`intro_barrow_votive`):
  fixed offering reliefs and candle niches, a fractured east wall and
  intruding roots. The ward key, offering vessels and breakable masonry
  retain their authored XY reference positions.
- `fantasy_barrow_wheelworks_layered` (`intro_barrow_wheelworks`):
  rear iron ventilation grilles, stationary ductwork and strapped masonry
  piers. These are not additional controls. The actual counterweight,
  sluice, portcullises and blade are represented separately as existing
  mechanism references. The preview is a still with both switches off;
  it does not simulate the mechanisms or damage volumes.

All new art is in `fantasy_barrow_service.py` and consists solely of
frontal XY cards. The saw preview adapter uses the existing publication
painter without changing its animation or published sheets. New decorative
cards have nonzero physical depth; Z=0 is reserved for reference geometry,
Scout and existing fixture, mechanism, pickup and breakable references.
Recessed decorative fixtures are proposed replacement placements, never
additional copies. Preserve the identities of actual breakable and
interactive entities when integrating these scenes. The foreground framing
is scenic, not additional traversable geometry. Background reliefs, ducts
and candle shelves are wall-mounted architectural details.

The preview is not a gameplay capture. One-way collision cells are drawn
as thin ledge faces; breakable masonry uses a geometry-aligned tile stand-in.
Some fixtures lack source-frame adapters (including the Watch Mound stake
trap and housing); chests, enemies, signs, and interactive switches are
not all represented. Actual room data, collision and encounter behavior
remain authoritative and unchanged. Do not export reference bands.

## V6 cistern, choir and archive chambers

Four room-local visual studies based on the same 8bdbb0af LDtk snapshot:

- `fantasy_barrow_bell_cistern_layered` (`intro_barrow_cistern`):
  damp rear piers, wet archways, mineral-stained bedrock and blind drain
  recesses. The existing 640 x 72 water volume is represented by the
  shared synchronized water cap/body flipbooks on XY cards. The pool
  and stepping blocks are reference geometry; the decorative spout is a
  proposed wall-mounted relocation on the rear pier, not a new source
  of simulation water. The foreground foot is low enough to show the
  basin and the west shaft remains open.
- `fantasy_barrow_bone_choir_layered` (`intro_barrow_bone_choir`):
  carved singers and sealed ossuary panels behind the bell assembly.
  The three actual breakable bells, frame and supporting joinery are
  preserved as fixture references. Joinery is fitted by height in the
  preview to avoid a false gap between the posts and frame.
- `fantasy_barrow_tally_vault_layered` (`intro_barrow_tally_vault`):
  recessed archive walls and carved tally tablets, behind the two ward
  gates and the authored salvage/breakable placements. The incised marks
  are ornamental; they do not encode an additional puzzle or story fact.
- `fantasy_barrow_reliquary_layered` (`intro_barrow_reliquary`):
  ceremonial heraldic reliefs, decorated piers and preserved royal canopy.
  Tomb fixtures proposed for the rear plane are supported there; actual
  breakable candles and bones retain their gameplay positions.

The nine new targets in `fantasy_barrow_inner_vaults.py` are flat frontal
XY elevations. The existing ceramic vessel fracture painters are exposed
through a source-only preview adapter. The water reference uses the shared
liquid art rather than a baked horizontal surface. New decorative cards
are all off the gameplay plane. Reference geometry, water, Scout, and
existing fixture/mechanism/breakable bands are not additional exports.

These are offline crops of the actual room layout, not runtime captures.
The cistern/reliquary iron grilles and the decorative refrigerator are
omitted (no source adapter); chests, NPCs, encounters and signs are also
not simulated. Existing fixture frames use uniform scale and may differ
from their runtime rectangular bounds. Only the declared visual supports
are checked. The runtime water and room generators are not changed.

## V7: geology, architectural variety and deeper openings

The nine interior studies now use `fantasy_barrow_geology.py`: shale, faulted
and wet rock faces, two irregular transparent rifts, hanging rock crowns,
and independent foreground roof/shelf profiles. The original entrance is
unchanged. These are all frontal XY elevations, not 3D solids or rendered
side faces. In the natural-heavy rooms a real alpha opening in the
intermediate rock card reveals separately placed rear faces. The far wall
and its new footing sit 100 room units behind the previous deep footing;
existing burial monuments retain their original positions. The additional
geology panels and hanging crowns use normal persistent Scene Composer
support constraints. Their paint keys follow the support solver rather than
requiring a special render order.

The Wheelworks, Bell Cistern and damaged Votive Mound have more exposed
bedrock; the Watch Mound and Bone Choir retain selected architectural bays.
The Royal Tomb, Tally Vault and Reliquary remain relatively formal. Some
repeated decorative arches, reliefs and ducts were removed from these study
recipes to expose the underlying geology. No existing-fixture,
existing-breakable, existing-mechanism, recessed-fixture, reference-geometry,
reference-water, or play-plane placement was modified. Removed cards were
scenery only. The new rock shelves do not add collision or loose props.

These remain offline room studies, not runtime placements. Integrate
through the spatial placement workflow when available, preserving existing
mechanisms and the gameplay plane. Do not export reference bands as new
scenery. The natural rifts are background recesses, not additional exits.

## V8: visual alignment pass

The nine interior recipes reuse the V7 flat XY art. Masonry joins extend
from the existing header tile grid to the visible upper edge of intact
piers and arcade spandrels. Broken arch openings remain open. Frieze
spacing follows the opaque width of the full panel; gaps in damaged
fragments remain intentional. Wall sconces mount on opaque masonry or
rock at the same depth. The geological rifts sit behind the memorial
layer and have their own support plane. Foreground shelves overlap more
strongly where the reference walk edges and fixtures remain visible.

This is a scene composition change, not a change to the level layout.
Do not export the reference geometry or existing fixture cards as new
scenery. No sprite publication, physics, room generation, story, or
runtime placement code changes are necessary when updating from V7.
