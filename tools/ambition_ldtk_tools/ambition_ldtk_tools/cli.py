"""Modal CLI for ambition_ldtk_tools.

Subcommands (those marked [TODO] are not yet wired and will print a hint):

    validate                       Validate the Ambition LDtk file.
    repair                         Repair editor metadata for round-trip.
    roundtrip                      Non-mutating round-trip smoke check.
    doctor                         Run roundtrip + validate.
    compact                        Re-format JSON arrays to LDtk editor style.
    list-metadata                  Print biome/music/ambient metadata per level.
    schema fetch                   Fetch the official LDtk JSON schema.
    schema validate                Run schema-only validation against an LDtk.

    area create <spec.yaml>        Author a new area / level from a YAML spec.
    door free-spots <room>         List free 48x96 door slots in a level.

    world init <target.ldtk>       Scaffold a new .ldtk file by cloning sandbox.ldtk defs.
    world auto-layout <ldtk>      Arrange Free-layout levels by LoadingZone graph
    world move-levels <src> <dst> Move whole levels to another world file (a dimension's own).
                                   (--strategy greedy/layered/clustered).

    generate hall-of-characters    Rebuild the Hall of Characters area spec from
                                   character_catalog.ron (pedestals, tiers, dialogue ids).

    diff semantic <before> <after> Review semantic LDtk changes without JSON noise
                                   (each side: a file or REV:PATH).
    diff range <rev1..rev2>        Semantic diff of each .ldtk changed in a commit range.
    diff normalize <ldtk>          Print the id-free canonical form (read-only).
    policy check|fix <ldtk>        Check/fix agent authoring policies.
    camera audit|auto-cover <ldtk> CameraZone placement and coverage helpers.
    asset catalog <ldtk>          List registered tilesets, entity sprites, and PNGs.
    asset link-entity-tile <ldtk> Point an entity def at a registered tileset tile.
    asset generate-editor-icons   Create placeholder editor icon PNGs.
    asset register-entity-icons   Generate the editor-icon atlas + wire every entity def's icon (one shot).
    asset editor-art <ldtk>       Dress the editor in the art the engine draws (IntGrid auto-rules + entity tiles).
    asset suggest/apply/validate-manifest
                                  Scaffold and apply visual manifests.

    level set-field [--level ID --set key=value | <spec.yaml>]
                                   Update level-scoped metadata (biome /
                                   music_track / ambient_profile / etc.).
    level clone <id> <new_id>      Copy a whole room under a new identifier with
                                   fresh ids (a second, independent instance).

    entity add <spec.yaml>         Add entity instance(s) into a level.
    entity set-field <spec.yaml>   Set field instances on existing entities.
    entity move      <spec.yaml>   Move an existing entity to new px/size.
    entity change-layer <ldtk>     Move selected entities to another Entities layer.
    entity delete    <spec.yaml>   Delete entity instance(s) from a level.
    entity query     [filters]     Read-only: list/query entities by level/type/field.
    entity check     [rect]        Read-only: report overlaps + nearest neighbor for a placement.
    layer check-entity-rules       Read-only: validate entity/layer placement policy.
    layer apply-entity-rules       Set LDtk tag filters so entities are only placeable on intended layers.

    def register-entity <spec>     Register a new entity definition.
    def upsert-entity <spec>       Reconcile entity defs with a declared manifest (uid-preserving).
    def update-entity <id> <ldtk>  Add new fields to an existing entity def.
    def sync-contract <ldtk>...    Add every field the entity contract rules on that a world lacks.

    tileset add <ldtk> <png> <grid> Register a tileset def from a PNG.
    tileset rebind <ldtk> <id> <png> Change a tileset's PNG path.

    link add         [TODO]
    link remove      [TODO]
    link check       [TODO]

    intgrid summarize <level>     Print per-value cell counts + bboxes for a layer.
    intgrid query     <rect>      Read-only: what IntGrid values are at a px/size rect.
    intgrid erase     <rect>      Zero out cells overlapping a px/size rect.
    intgrid paint    <rect>       Set cells overlapping the rect to --value (1=Solid).
    gates audit       <level>      Read-only: switches/lock walls/triggers/breakables + targets.

    vocabulary list               Read-only: what can be placed + a census of authored values.
    vocabulary check              Read-only: placements that omit a field their siblings author.

    room describe     --level X    Read-only: summarize a room for chat/sandbox design.
    room render       --level X    Render a room to SVG/PNG without launching LDtk/game.
    room bundle-debug --level X    Bundle summary + render + traces/specs for upload.

The TODO subcommands are placeholders — the package was migrated from
several standalone scripts and these slots are reserved so the surface
stays stable while we backfill them.
"""

from __future__ import annotations

import argparse
import sys
from pathlib import Path


def _todo(name: str) -> int:
    print(
        f"[TODO] '{name}' is not implemented yet. The CLI surface is reserved "
        f"so callers do not break when it lands. Please file or pick this up.",
        file=sys.stderr,
    )
    return 64  # EX_USAGE-ish


def _delegate(module_path: str, argv: list[str]) -> int:
    """Import a script-style module and call its main(argv)."""
    from importlib import import_module

    mod = import_module(module_path)
    if not hasattr(mod, "main"):
        print(f"internal error: module {module_path} has no main()", file=sys.stderr)
        return 70
    return int(mod.main(argv))


# ---- Command implementations (most are thin wrappers around legacy mains) ----


def cmd_validate(args, rest):
    return _delegate("ambition_ldtk_tools.validate", rest)


def cmd_repair(args, rest):
    return _delegate("ambition_ldtk_tools.repair", rest)


def cmd_roundtrip(args, rest):
    return _delegate("ambition_ldtk_tools.roundtrip", rest)


def cmd_doctor(args, rest):
    """Run roundtrip + validate, reporting both diagnostics when possible."""
    roundtrip_rc = _delegate("ambition_ldtk_tools.roundtrip", rest)
    validate_rc = _delegate("ambition_ldtk_tools.validate", rest)
    return roundtrip_rc or validate_rc


def cmd_compact(args, rest):
    return _delegate("ambition_ldtk_tools.compact", rest)


def cmd_list_metadata(args, rest):
    return _delegate("ambition_ldtk_tools.list_metadata", rest)


def cmd_schema(args, rest):
    if args.schema_action == "fetch":
        return _delegate("ambition_ldtk_tools.schema", rest)
    if args.schema_action == "validate":
        # Delegate to validate with --schema flag handling.
        return _delegate("ambition_ldtk_tools.validate", rest)
    return _todo(f"schema {args.schema_action}")


def cmd_area(args, rest):
    if args.area_action == "create":
        return _delegate("ambition_ldtk_tools.area_authoring", rest)
    return _todo(f"area {args.area_action}")


def cmd_world(args, rest):
    if args.world_action == "init":
        return _delegate("ambition_ldtk_tools.world_init", rest)
    if args.world_action == "starter":
        return _delegate("ambition_ldtk_tools.world_starter", rest)
    if args.world_action == "repack":
        return _delegate(
            "ambition_ldtk_tools.edit.world_repack", [args.world_action, *rest]
        )
    if args.world_action == "move-levels":
        return _delegate("ambition_ldtk_tools.edit.world_move", rest)
    if args.world_action == "auto-layout":
        return _delegate(
            "ambition_ldtk_tools.edit.world_layout", [args.world_action, *rest]
        )
    return _todo(f"world {args.world_action}")


def cmd_generate(args, rest):
    if args.generate_action == "hall-of-characters":
        return _delegate("ambition_ldtk_tools.generate_hall_of_characters", rest)
    return _todo(f"generate {args.generate_action}")


def cmd_dialogue(args, rest):
    if args.dialogue_action == "lint":
        return _delegate("ambition_ldtk_tools.dialogue_lint", rest)
    return _todo(f"dialogue {args.dialogue_action}")


def cmd_diff(args, rest):
    if args.diff_action in {"semantic", "range", "normalize"}:
        return _delegate("ambition_ldtk_tools.edit.semantic_diff", [args.diff_action, *rest])
    return _todo(f"diff {args.diff_action}")


def cmd_policy(args, rest):
    if args.policy_action in {"check", "fix"}:
        return _delegate("ambition_ldtk_tools.edit.policy", [args.policy_action, *rest])
    return _todo(f"policy {args.policy_action}")


def cmd_camera(args, rest):
    if args.camera_action in {"audit", "auto-cover"}:
        return _delegate("ambition_ldtk_tools.edit.camera", [args.camera_action, *rest])
    return _todo(f"camera {args.camera_action}")


def cmd_asset(args, rest):
    if args.asset_action in {
        "catalog",
        "link-entity-tile",
        "generate-editor-icons",
        "register-entity-icons",
        "suggest-manifest",
        "apply-manifest",
        "validate-manifest",
        "preview-manifest",
    }:
        return _delegate("ambition_ldtk_tools.edit.assets", [args.asset_action, *rest])
    if args.asset_action == "describe":
        return _delegate("ambition_ldtk_tools.edit.look", rest)
    if args.asset_action == "editor-art":
        return _delegate(
            "ambition_ldtk_tools.edit.editor_art", [args.asset_action, *rest]
        )
    return _todo(f"asset {args.asset_action}")


def cmd_door(args, rest):
    if args.door_action == "free-spots":
        # area_authoring exposes --list-free-spots <room>; forward through.
        return _delegate(
            "ambition_ldtk_tools.area_authoring", ["--list-free-spots", *rest]
        )
    if args.door_action == "snap":
        # area_authoring exposes --snap-to-surface; forward through.
        return _delegate(
            "ambition_ldtk_tools.area_authoring", ["--snap-to-surface", *rest]
        )
    return _todo(f"door {args.door_action}")


def cmd_terrain(args, rest):
    if args.terrain_action == "paint":
        return _delegate("ambition_ldtk_tools.terrain", rest)
    if args.terrain_action == "palette":
        return _delegate("ambition_ldtk_tools.terrain", ["--palette-only", *rest])
    return _todo(f"terrain {args.terrain_action}")


def cmd_level(args, rest):
    if args.level_action == "set-field":
        return _delegate("ambition_ldtk_tools.edit.level_set_field", rest)
    if args.level_action == "diff-specs":
        return _delegate("ambition_ldtk_tools.edit.spec_diff", rest)
    if args.level_action == "delete":
        return _delegate("ambition_ldtk_tools.edit.level_delete", rest)
    if args.level_action == "add-field-def":
        return _delegate("ambition_ldtk_tools.edit.level_add_field_def", rest)
    if args.level_action == "clone":
        return _delegate("ambition_ldtk_tools.edit.level_clone", rest)
    if args.level_action == "ownership":
        return _delegate("ambition_ldtk_tools.generated_record", rest)
    if args.level_action == "regenerate":
        return _delegate("ambition_ldtk_tools.regenerate", rest)
    if args.level_action == "overrides":
        return _delegate("ambition_ldtk_tools.room_overrides", rest)
    return _todo(f"level {args.level_action}")


def cmd_entity(args, rest):
    if args.entity_action in {"add", "duplicate", "set-field", "move", "delete"}:
        from ambition_ldtk_tools.edit import entity_edit

        return entity_edit.main(args.entity_action, rest)
    if args.entity_action == "change-layer":
        return _delegate("ambition_ldtk_tools.edit.entity_layer_rules", [args.entity_action, *rest])
    if args.entity_action == "query":
        return _delegate("ambition_ldtk_tools.edit.query", rest)
    if args.entity_action in {"probe", "measure"}:
        return _delegate("ambition_ldtk_tools.edit.probe", rest)
    if args.entity_action == "check":
        return _delegate("ambition_ldtk_tools.edit.check", rest)
    if args.entity_action == "snap-to-floor":
        return _delegate("ambition_ldtk_tools.edit.snap_to_floor", rest)
    if args.entity_action == "even-space":
        # area_authoring exposes --even-space-entities; forward through.
        return _delegate(
            "ambition_ldtk_tools.area_authoring",
            ["--even-space-entities", *rest],
        )
    return _todo(f"entity {args.entity_action}")


def cmd_def(args, rest):
    if args.def_action == "register-entity":
        return _delegate("ambition_ldtk_tools.edit.defs", rest)
    if args.def_action == "upsert-entity":
        return _delegate("ambition_ldtk_tools.edit.upsert_entity", rest)
    if args.def_action == "object-templates":
        return _delegate("ambition_ldtk_tools.edit.object_templates", rest)
    if args.def_action == "sync-contract":
        return _delegate("ambition_ldtk_tools.edit.sync_contract", rest)
    if args.def_action == "update-entity":
        # update_entity's argparse owns its surface; prepend the
        # action verb so the existing per-tool parser sees it
        # positionally (same pattern as `tileset add`).
        return _delegate(
            "ambition_ldtk_tools.edit.update_entity",
            [args.def_action, *rest],
        )
    return _todo(f"def {args.def_action}")


def cmd_mount(args, rest):
    if args.mount_action == "split":
        return _delegate("ambition_ldtk_tools.mount_split", rest)
    return _todo(f"mount {args.mount_action}")


def cmd_layer(args, rest):
    if args.layer_action == "split-entities":
        return _delegate(
            "ambition_ldtk_tools.edit.layer_split_entities",
            [args.layer_action, *rest],
        )
    if args.layer_action in {"check-entity-rules", "apply-entity-rules"}:
        return _delegate(
            "ambition_ldtk_tools.edit.entity_layer_rules",
            [args.layer_action, *rest],
        )
    return _todo(f"layer {args.layer_action}")


def cmd_tileset(args, rest):
    if args.tileset_action == "add":
        # The tileset module's argparse owns its surface; prepend the
        # action verb so the existing per-tool parser sees it
        # positionally (matches the `intgrid summarize/erase` pattern).
        return _delegate(
            "ambition_ldtk_tools.edit.tilesets", [args.tileset_action, *rest]
        )
    if args.tileset_action == "rebind":
        return _delegate("ambition_ldtk_tools.edit.tileset_rebind", rest)
    if args.tileset_action == "add-layer":
        return _delegate(
            "ambition_ldtk_tools.edit.tile_layers", [args.tileset_action, *rest]
        )
    if args.tileset_action == "paint":
        return _delegate(
            "ambition_ldtk_tools.edit.tile_paint", [args.tileset_action, *rest]
        )
    return _todo(f"tileset {args.tileset_action}")


def cmd_link(args, rest):
    return _todo(f"link {args.link_action}")


def cmd_intgrid(args, rest):
    if args.intgrid_action in {"summarize", "query", "erase", "paint"}:
        # Forward the action + leftover argv (the --layer / --level /
        # --px / --size / --value flags) to the dedicated module so its
        # own argparse owns the surface.
        return _delegate(
            "ambition_ldtk_tools.edit.intgrid",
            [args.intgrid_action, *rest],
        )
    return _todo(f"intgrid {args.intgrid_action}")


def cmd_gates(args, rest):
    if args.gates_action == "audit":
        return _delegate("ambition_ldtk_tools.edit.gates", rest)
    return _todo(f"gates {args.gates_action}")


def cmd_route_map(args, rest):
    return _delegate("ambition_ldtk_tools.route_map", rest)


def cmd_arch(args, rest):
    return _delegate("ambition_ldtk_tools.edit.arch", [args.arch_action, *rest])


def cmd_portal(args, rest):
    if args.portal_action == "pair":
        return _delegate("ambition_ldtk_tools.edit.portals", rest)
    return _todo(f"portal {args.portal_action}")


def _hoist_before_action(rest: list[str], flag: str, command: str):
    """Split `rest` into (args before the action, args after it) for `flag`.

    A delegated module that owns `--ldtk` on its TOP-level parser wants
    `--ldtk FILE <action> ...`, but the modal CLI has already consumed the
    action, so the user's natural `<action> --ldtk FILE ...` arrives with the
    flag in the tail. Returns `None` when the flag is given no value.
    """
    before: list[str] = []
    after: list[str] = []
    it = iter(rest)
    for item in it:
        if item == flag:
            try:
                value = next(it)
            except StopIteration:
                print(f"{command}: {flag} requires a path", file=sys.stderr)
                return None
            before.extend([flag, value])
        else:
            after.append(item)
    return before, after


def cmd_room(args, rest):
    if args.room_action in {"describe", "view", "render", "bundle-debug", "relationships"}:
        # `room.py` owns its argparse surface. The modal parser only captures
        # the action, so normalize `room describe --ldtk FILE ...` into the
        # delegated parser's expected `--ldtk FILE describe ...` shape.
        split = _hoist_before_action(rest, "--ldtk", "room")
        if split is None:
            return 64
        before_action, after_action = split
        return _delegate(
            "ambition_ldtk_tools.room",
            [*before_action, args.room_action, *after_action],
        )
    if args.room_action == "owners":
        return _delegate("ambition_ldtk_tools.room_owners", rest)
    if args.room_action == "show":
        return _delegate("ambition_ldtk_tools.room_model", rest)
    if args.room_action == "edit":
        return _delegate("ambition_ldtk_tools.room_edit", rest)
    if args.room_action == "compile-spec":
        return _delegate("ambition_ldtk_tools.edit.room_spec", ["compile", *rest])
    return _todo(f"room {args.room_action}")


def cmd_vocabulary(args, rest):
    # Same shape as `room`: `vocabulary.py` owns `--ldtk` on its top parser.
    split = _hoist_before_action(rest, "--ldtk", "vocabulary")
    if split is None:
        return 64
    before_action, after_action = split
    return _delegate(
        "ambition_ldtk_tools.vocabulary",
        [*before_action, args.vocabulary_action, *after_action],
    )


# ---- Parser construction ------------------------------------------------------


def build_parser() -> argparse.ArgumentParser:
    ap = argparse.ArgumentParser(
        prog="ambition_ldtk_tools",
        description=__doc__,
        formatter_class=argparse.RawDescriptionHelpFormatter,
    )
    sub = ap.add_subparsers(dest="command", required=True)

    sp_validate = sub.add_parser("validate", help="Validate the Ambition LDtk file")
    sp_validate.set_defaults(func=cmd_validate)

    sp_repair = sub.add_parser("repair", help="Repair editor metadata in the LDtk file")
    sp_repair.set_defaults(func=cmd_repair)

    sp_roundtrip = sub.add_parser(
        "roundtrip", help="Non-mutating round-trip smoke check"
    )
    sp_roundtrip.set_defaults(func=cmd_roundtrip)

    sp_doctor = sub.add_parser("doctor", help="Run roundtrip + validate")
    sp_doctor.set_defaults(func=cmd_doctor)

    sp_compact = sub.add_parser(
        "compact", help="Compact LDtk JSON arrays to editor style"
    )
    sp_compact.set_defaults(func=cmd_compact)

    sp_list_metadata = sub.add_parser(
        "list-metadata",
        help="Print biome/music/ambient metadata per level",
    )
    sp_list_metadata.set_defaults(func=cmd_list_metadata)

    # schema {fetch,validate}
    sp_schema = sub.add_parser("schema", help="Schema fetch/validate helpers")
    schema_sub = sp_schema.add_subparsers(dest="schema_action", required=True)
    schema_sub.add_parser("fetch", help="Fetch the official LDtk JSON schema")
    schema_sub.add_parser("validate", help="Run schema-only validation against an LDtk")
    sp_schema.set_defaults(func=cmd_schema)

    # area create
    sp_area = sub.add_parser("area", help="Area authoring")
    area_sub = sp_area.add_subparsers(dest="area_action", required=True)
    area_sub.add_parser("create", help="Create an area/level from a spec")
    sp_area.set_defaults(func=cmd_area)

    # world init
    sp_world = sub.add_parser("world", help="Multi-file world helpers")
    world_sub = sp_world.add_subparsers(dest="world_action", required=True)
    world_sub.add_parser(
        "init",
        help="Scaffold a new .ldtk file by cloning sandbox.ldtk defs",
    )
    world_sub.add_parser(
        "starter",
        help="Write the first map of a new game: layers to paint on, ground rules, one room",
    )
    world_sub.add_parser(
        "repack",
        help=(
            "Re-pack levels into an edge-adjacent horizontal chain "
            "(GridVania-friendly). Usage: world repack <ldtk> "
            "[--start-x N] [--start-y N] [--order L1,L2,...] "
            "(--in-place | --output PATH)"
        ),
    )
    world_sub.add_parser(
        "auto-layout",
        help=(
            "Arrange Free-layout levels by LoadingZone graph while preserving "
            "activeArea groups. Usage: world auto-layout <ldtk> "
            "[--start central_hub_main] [--origin 0,0] [--gap 256] [--padding N] [--svg-report PATH] "
            "(--dry-run | --in-place | --output PATH)"
        ),
    )
    world_sub.add_parser(
        "move-levels",
        help=(
            "Move whole levels to another world file (a dimension's own), keeping "
            "their ids and iids. Usage: world move-levels <src> <dst> --level L ... "
            "[--prefix P] [--init --identifier IID --uid-base N] [--dry-run]"
        ),
    )
    sp_world.set_defaults(func=cmd_world)

    # generate {hall-of-characters}
    sp_generate = sub.add_parser(
        "generate",
        help="Regenerate procedurally-authored levels from their source-of-truth data",
    )
    generate_sub = sp_generate.add_subparsers(dest="generate_action", required=True)
    generate_sub.add_parser(
        "hall-of-characters",
        help=(
            "Rebuild the Hall of Characters area spec from character_catalog.ron "
            "(pedestals, tiers, dialogue ids). Usage: generate hall-of-characters "
            "[--catalog PATH] [--out PATH] [--print-summary]"
        ),
    )
    sp_generate.set_defaults(func=cmd_generate)

    # dialogue {lint}
    sp_dialogue = sub.add_parser("dialogue", help="Yarn dialogue helpers")
    dialogue_sub = sp_dialogue.add_subparsers(dest="dialogue_action", required=True)
    dialogue_sub.add_parser(
        "lint",
        help=(
            "Lint Yarn files for malformed markup tags (e.g. a bracketed stage "
            "direction the runtime parses as a tag and panics on). Usage: "
            "dialogue lint [--root DIR]"
        ),
    )
    sp_dialogue.set_defaults(func=cmd_dialogue)

    # diff {semantic}
    sp_diff = sub.add_parser("diff", help="Semantic LDtk diffs")
    diff_sub = sp_diff.add_subparsers(dest="diff_action", required=True)
    diff_sub.add_parser("semantic", help="Compare two LDtk files (path or REV:PATH): authored changes apart from noise")
    diff_sub.add_parser("range", help="Semantic diff of every .ldtk that changed in REV1..REV2 (--repo DIR)")
    diff_sub.add_parser("normalize", help="Print the id-free canonical form of an LDtk file (never edits it)")
    sp_diff.set_defaults(func=cmd_diff)

    # policy {check,fix}
    sp_policy = sub.add_parser("policy", help="Agent/CI LDtk policy checks")
    policy_sub = sp_policy.add_subparsers(dest="policy_action", required=True)
    policy_sub.add_parser("check", help="Check LDtk authoring policy rules")
    policy_sub.add_parser("fix", help="Apply safe policy fixes such as entity layer moves")
    sp_policy.set_defaults(func=cmd_policy)

    # camera {audit,auto-cover}
    sp_camera = sub.add_parser("camera", help="CameraZone audit and auto-cover helpers")
    camera_sub = sp_camera.add_subparsers(dest="camera_action", required=True)
    camera_sub.add_parser("audit", help="Check CameraZone layer placement and coverage")
    camera_sub.add_parser("auto-cover", help="Create/update a CameraZone covering a level play rect")
    sp_camera.set_defaults(func=cmd_camera)

    # asset helpers
    sp_asset = sub.add_parser("asset", help="Asset/tileset/entity-sprite helpers")
    asset_sub = sp_asset.add_subparsers(dest="asset_action", required=True)
    asset_sub.add_parser(
        "describe",
        help="What a look is, for placing it: registered?, published?, frame, body box, rows, anchors, "
        "placements. Usage: asset describe LOOK | --find TEXT",
    )
    asset_sub.add_parser("catalog", help="List registered tilesets, editor sprites, and PNG assets")
    asset_sub.add_parser("link-entity-tile", help="Point an entity def at a registered tileset tileRect")
    asset_sub.add_parser("generate-editor-icons", help="Create placeholder editor icon PNGs")
    asset_sub.add_parser("register-entity-icons", help="One shot: generate the editor-icon atlas + wire every entity def to its icon")
    asset_sub.add_parser("suggest-manifest", help="Print or write a draft visual manifest")
    asset_sub.add_parser("apply-manifest", help="Register tilesets and entity editor icons from a visual manifest")
    asset_sub.add_parser("validate-manifest", help="Validate LDtk visual refs against a manifest")
    asset_sub.add_parser("preview-manifest", help="Render a visual manifest HTML preview")
    asset_sub.add_parser(
        "editor-art",
        help="Dress a world's editor visuals in the art the engine actually draws",
    )
    sp_asset.set_defaults(func=cmd_asset)

    # door free-spots / door snap
    sp_door = sub.add_parser("door", help="Door helpers")
    door_sub = sp_door.add_subparsers(dest="door_action", required=True)
    door_sub.add_parser("free-spots", help="List free 48x96 door slots in a level")
    door_sub.add_parser(
        "snap",
        help="Snap a door to the nearest Collision surface; forwards to "
        "area-authoring's --snap-to-surface flag. Usage: door snap <room> --x N "
        "[--door-w 48] [--door-h 96] [--prefer-y N]",
    )
    sp_door.set_defaults(func=cmd_door)

    sp_terrain = sub.add_parser(
        "terrain", help="Painted terrain: the Terrain and Track IntGrid layers"
    )
    terrain_sub = sp_terrain.add_subparsers(dest="terrain_action", required=True)
    terrain_sub.add_parser(
        "paint",
        help="Add the painted layers if missing and paint a level's cells from a "
        "JSON spec. Usage: terrain paint <spec.json> --ldtk <file>",
    )
    terrain_sub.add_parser(
        "palette",
        help="Write the palette tileset image the editor draws the painted layers "
        "with, beside the world. Git does not keep it. Usage: terrain palette --ldtk <file>",
    )
    sp_terrain.set_defaults(func=cmd_terrain)

    # level set-field
    sp_level = sub.add_parser("level", help="Level (room) metadata edits")
    level_sub = sp_level.add_subparsers(dest="level_action", required=True)
    level_sub.add_parser(
        "set-field",
        help=(
            "Set level field instances (biome / music_track / "
            "ambient_profile / visual_theme / etc.) on existing levels"
        ),
    )
    level_sub.add_parser(
        "diff-specs",
        help=(
            "Read-only: compare each named area spec's "
            "world_x/world_y/px_wid/px_hei against the live LDtk and "
            "report any drift. Use --ldtk <file>. Exits non-zero if "
            "any spec disagrees (CI-friendly)."
        ),
    )
    level_sub.add_parser(
        "delete",
        help=(
            "Delete a whole level (room) from an LDtk file. Usage: "
            "level delete <level_id> [--ldtk PATH] (--in-place | --output PATH) "
            "[--backup]. Use when relocating a level to its own secondary world."
        ),
    )
    level_sub.add_parser(
        "clone",
        help=(
            "Copy a whole level under a new identifier with fresh ids (its "
            "in-level EntityRefs re-pointed, its activeArea its own). Usage: "
            "level clone <level_id> <new_id> --world-x X --world-y Y [--ldtk PATH] "
            "(--in-place | --output PATH). For a second, independent instance of a room."
        ),
    )
    level_sub.add_parser(
        "ownership",
        help=(
            "Who owns each level: its generator or the LDtk file. Usage: level "
            "ownership status|adopt|release [<level>...] --ldtk PATH. `status` lists "
            "levels edited in LDtk since their generator wrote them (exit 1 if any); "
            "`adopt` makes levels LDtk-owned, so their generator skips them; "
            "`survey <spec>...` says which levels the specs still make as the world holds them."
        ),
    )
    level_sub.add_parser(
        "regenerate",
        help=(
            "Make one generator-made room again, whole (spec, paints, entity adds), "
            "leaving other rooms alone. Usage: level regenerate <level> [--dry-run]"
        ),
    )
    level_sub.add_parser(
        "overrides",
        help=(
            "Edits to a generator room that its regeneration keeps (<world>.overrides.json). "
            "Usage: level overrides capture <level> [--dry-run] turns the room's LDtk edits "
            "into overrides and makes it regenerable again; level overrides list <level>."
        ),
    )
    level_sub.add_parser(
        "add-field-def",
        help=(
            "Register a new levelField DEFINITION so specs / set-field can "
            "author it. Usage: level add-field-def <name> --type Bool|String|Int|Float "
            "[--doc TEXT] [--default V] <ldtk> (--in-place | --output PATH). "
            "Idempotent: re-adding an existing field is a no-op."
        ),
    )
    sp_level.set_defaults(func=cmd_level)

    # entity {add,set-field,move,delete,even-space}
    # route-map — a set of rooms and the zones between them, listed or drawn
    sp_route_map = sub.add_parser(
        "route-map",
        help=(
            "A route map of rooms drawn from their loading zones: route-map (--area NAME | "
            "--rooms a,b,c) [--name ROOM=TEXT] [--at ROOM=X,Y] [--svg OUT] [--json]. Drops are "
            "one-way zones; gated shortcuts have a breakable or lock wall at their mouth."
        ),
    )
    sp_route_map.set_defaults(func=cmd_route_map)

    # arch move — move a gate's arch (zone, ring, portal, terminal) as one unit
    sp_arch = sub.add_parser("arch", help="Gate arch authoring")
    arch_sub = sp_arch.add_subparsers(dest="arch_action", required=True)
    arch_sub.add_parser(
        "move",
        help=(
            "Move a gate's arch as one unit: arch move --gate ZONE_ID [--by=DX,DY] "
            "[--terminal-by=DX,DY] (--dry-run | --in-place | --output PATH). Its parts "
            "are read from gate_network.ron and gate_portals.ron."
        ),
    )
    arch_sub.add_parser(
        "show",
        help="Where a body stands to use each gate's zone and terminal: arch show [--gate ZONE_ID [--svg OUT]].",
    )
    sp_arch.set_defaults(func=cmd_arch)

    # portal pair — author a linked pair in one command
    sp_portal = sub.add_parser("portal", help="Portal authoring")
    portal_sub = sp_portal.add_subparsers(dest="portal_action", required=True)
    portal_sub.add_parser(
        "pair",
        help=(
            "Place a LINKED portal pair. Usage: portal pair --level <id> "
            "--channel <color|cN> --a X Y NORMAL --b X Y NORMAL [--id PREFIX] "
            "[--name NAME] (--in-place | --output PATH). NORMAL ∈ "
            "{up,down,left,right}; the partner color is assigned automatically."
        ),
    )
    sp_portal.set_defaults(func=cmd_portal)

    sp_entity = sub.add_parser("entity", help="Entity instance edits")
    entity_sub = sp_entity.add_subparsers(dest="entity_action", required=True)
    entity_sub.add_parser("add", help="Place a new entity: --level L --identifier T --px X Y [--size W H] [--set k=v]")
    entity_sub.add_parser("duplicate", help="Copy an entity: --level L --iid I [--px X Y] [--set k=v]")
    entity_sub.add_parser("set-field", help="Set fields: --level L --iid I --set k=v [--set ...]")
    entity_sub.add_parser("move", help="Move or resize: --level L --iid I --px X Y [--size W H]")
    entity_sub.add_parser(
        "change-layer",
        help=(
            "Move selected entity instances to another Entities layer. "
            "Usage: entity change-layer <ldtk> --identifier CameraZone "
            "--to-layer AmbitionCameras [--from-layer Ambition] "
            "(--dry-run | --in-place | --output PATH)"
        ),
    )
    entity_sub.add_parser("delete", help="Delete an entity: --level L --iid I")
    entity_sub.add_parser(
        "query",
        help=(
            "Read-only listing of entities by level/type/field. "
            "Use --level, --identifier, --field NAME=VALUE, --iid. "
            "Default output is a table; --format json for structured."
        ),
    )
    entity_sub.add_parser(
        "probe",
        help=(
            "Read-only spatial facts: box, cells inside, floor below, headroom "
            "above (over a mover's sweep), movers crossing, neighbours, art "
            "anchors. Usage: entity probe --level L --iid I [--iid J] [--json]"
        ),
    )
    entity_sub.add_parser("measure", help="Older name of `entity probe`")
    entity_sub.add_parser(
        "check",
        help=(
            "Read-only: report overlaps and nearest-neighbor distance for "
            "a hypothetical placement. Pair with `door snap` to verify a "
            "slot is safe before `entity add`. Use --level, --px X,Y, "
            "--size W,H, optionally --against / --ignore / --ignore-iid "
            "/ --min-spacing. Exits non-zero on overlap or under-spaced."
        ),
    )
    entity_sub.add_parser(
        "even-space",
        help="Even-space entities of one type along x in a level. "
        "Usage: entity even-space <room> [--entity-type ID] [--y-row Y] "
        "[--strategy preserve-ends|fit] [--start-x N --end-x N]",
    )
    entity_sub.add_parser(
        "snap-to-floor",
        help=(
            "Drop an entity onto the nearest Solid/OneWayUp surface beneath "
            "its x-span (treats one-way platforms as floor, unlike measure). "
            "Use --level, --iid / --identifier [--match k=v], optionally --x "
            "to reposition first, --prefer-y, --dry-run."
        ),
    )
    sp_entity.set_defaults(func=cmd_entity)

    # def {register-entity, upsert-entity, update-entity}
    sp_def = sub.add_parser("def", help="Definition edits")
    def_sub = sp_def.add_subparsers(dest="def_action", required=True)
    def_sub.add_parser("register-entity", help="Register a new entity definition")
    def_sub.add_parser(
        "object-templates",
        help="Give a map the entity `Object`, with the names of a game's object templates",
    )
    def_sub.add_parser(
        "upsert-entity",
        help=(
            "Reconcile entity defs with a declared manifest, preserving uids and "
            "instance values. Usage: def upsert-entity <spec> --ldtk <ldtk> "
            "(--in-place | --output PATH | --dry-run). Destroying an authored "
            "value needs --drop-instance-values ENTITY.FIELD per field."
        ),
    )
    def_sub.add_parser(
        "update-entity",
        help=(
            "Add fields to an existing entity def. "
            "Usage: def update-entity <identifier> <ldtk> "
            "--add-field name:type[:default] [--add-field ...] "
            "(--in-place | --output PATH)"
        ),
    )
    def_sub.add_parser(
        "sync-contract",
        help=(
            "Add to a world's entity defs every field the entity contract rules "
            "on that they lack, typed as a sibling world types it or from the "
            "contract. Usage: def sync-contract <ldtk>... (--dry-run | --in-place)"
        ),
    )
    sp_def.set_defaults(func=cmd_def)

    # mount split — ADR 0020 fused-composite → linked mount+rider pair migration
    sp_mount = sub.add_parser("mount", help="Mount authoring (ADR 0020)")
    mount_sub = sp_mount.add_subparsers(dest="mount_action", required=True)
    mount_sub.add_parser(
        "split",
        help=(
            "Split fused composite EnemySpawns (pirate_on_shark / "
            "pirate_heavy_on_shark) into linked mount+rider pairs. "
            "Usage: mount split <ldtk> (--in-place | --output PATH)"
        ),
    )
    sp_mount.set_defaults(func=cmd_mount)

    # tileset add
    sp_tileset = sub.add_parser("tileset", help="Tileset definition edits")
    tileset_sub = sp_tileset.add_subparsers(dest="tileset_action", required=True)
    tileset_sub.add_parser(
        "add",
        help=(
            "Register a tileset def from a PNG. "
            "Usage: tileset add <ldtk> <png> <grid_size> "
            "[--identifier NAME] [--padding N] [--spacing N] "
            "(--dry-run | --in-place | --output PATH)"
        ),
    )
    tileset_sub.add_parser(
        "rebind",
        add_help=False,
        help="Change a tileset's PNG path and refresh its layer instances.",
    )
    tileset_sub.add_parser(
        "add-layer",
        help=(
            "Add a Tiles layer def + empty per-level instances. "
            "Usage: tileset add-layer <ldtk> <tileset_identifier> "
            "[--layer-identifier NAME] [--display-opacity F] "
            "(--in-place | --output PATH)"
        ),
    )
    tileset_sub.add_parser(
        "paint",
        help=(
            "Paint tiles into a Tiles layer instance from an IntGrid "
            "source layer or a recipe. Usage: tileset paint <ldtk> "
            "<level> <layer> --from-intgrid SRC --map VALUE=TILE "
            "[--map VALUE=TILE ...] (--in-place | --output PATH)"
        ),
    )
    sp_tileset.set_defaults(func=cmd_tileset)

    # link {add,remove,check}
    sp_link = sub.add_parser("link", help="[TODO] Entity link helpers")
    link_sub = sp_link.add_subparsers(dest="link_action", required=True)
    link_sub.add_parser("add")
    link_sub.add_parser("remove")
    link_sub.add_parser("check")
    sp_link.set_defaults(func=cmd_link)

    # layer {split-entities,check-entity-rules,apply-entity-rules}
    sp_layer = sub.add_parser("layer", help="Layer-level edits")
    layer_sub = sp_layer.add_subparsers(dest="layer_action", required=True)
    layer_sub.add_parser(
        "split-entities",
        help=(
            "Move all entities of one `__identifier` into their own "
            "Entities-type layer so the editor can lock/hide that layer "
            "independently. Usage: layer split-entities <ldtk> "
            "--type CameraZone --to-layer AmbitionCameras "
            "[--from-layer Ambition] (--in-place | --output PATH)"
        ),
    )
    layer_sub.add_parser(
        "check-entity-rules",
        help=(
            "Read-only: validate that restricted entity types live on their "
            "intended layer. Defaults include CameraZone=AmbitionCameras; "
            "override/repeat with --rule Entity=Layer."
        ),
    )
    layer_sub.add_parser(
        "apply-entity-rules",
        help=(
            "Update LDtk entity tags + layer required/excluded tags so the "
            "editor only offers restricted entity types on intended layers. "
            "Usage: layer apply-entity-rules <ldtk> --type CameraZone "
            "--to-layer AmbitionCameras [--from-layer Ambition] "
            "(--dry-run | --in-place | --output PATH)"
        ),
    )
    sp_layer.set_defaults(func=cmd_layer)

    # intgrid {summarize,erase,paint}
    sp_intgrid = sub.add_parser("intgrid", help="IntGrid layer edits")
    intgrid_sub = sp_intgrid.add_subparsers(dest="intgrid_action", required=True)
    intgrid_sub.add_parser(
        "summarize",
        help="Print per-value cell counts + bboxes for an IntGrid layer",
    )
    intgrid_sub.add_parser(
        "query",
        help="Read-only: list the IntGrid values present in a px/size rect "
        "(what collision/hazard/etc. is at a location)",
    )
    intgrid_sub.add_parser(
        "erase",
        help="Zero out every IntGrid cell overlapping a given px/size rect",
    )
    intgrid_sub.add_parser(
        "paint",
        help="Set every IntGrid cell overlapping a given px/size rect to "
        "--value (1=Solid, 2=OneWayPlatform, etc.)",
    )
    sp_intgrid.set_defaults(func=cmd_intgrid)

    sp_doors = sub.add_parser("doors", help="Check door art and return routes")
    doors_sub = sp_doors.add_subparsers(dest="doors_action", required=True)
    doors_sub.add_parser("audit", help="List SceneArt doors to inspect and indirect returns")
    sp_doors.set_defaults(func=lambda args, rest: _delegate("ambition_ldtk_tools.doors", rest))

    # gates {audit}
    sp_gates = sub.add_parser("gates", help="Audit gating / destructible elements")
    gates_sub = sp_gates.add_subparsers(dest="gates_action", required=True)
    gates_sub.add_parser(
        "audit",
        help="Read-only: list a level's switches / lock walls / encounter "
        "triggers / breakables and what each switch targets",
    )
    sp_gates.set_defaults(func=cmd_gates)

    # room {describe,render,bundle-debug}
    sp_room = sub.add_parser("room", help="Room inspection/render/debug-bundle helpers")
    room_sub = sp_room.add_subparsers(dest="room_action", required=True)
    room_sub.add_parser(
        "describe",
        help=(
            "Read-only: summarize a level's size, IntGrid values, entities, "
            "gravity zones, loading zones, moving platforms, cameras, and "
            "static review notes. Usage: room describe --level <id> "
            "[--ldtk FILE] [--format text|json] [--entities]"
        ),
    )
    room_sub.add_parser(
        "owners",
        help=(
            "Read-only: every object of a room with its one owner and the command or "
            "file that changes it. Usage: room owners --level <id> [--format json] | room owners --census"
        ),
    )
    room_sub.add_parser(
        "edit",
        help=(
            "One agent call: apply a batch of dress operations (props, entities, cells, cards, "
            "backdrop) to each owner together, print only the validation issues the edit adds, "
            "and write before/after renders and the semantic diff. Usage: room edit --level <id> "
            "--ops batch.json [--render out/] [--dry-run] [--format json]"
        ),
    )
    room_sub.add_parser(
        "show",
        help=(
            "Read-only: the room model (backdrop, cards, cells, entities with pictures, labels, "
            "the overrides its generator keeps). Usage: room show --level <id> [--format json]"
        ),
    )
    room_sub.add_parser(
        "view",
        help=(
            "Read-only text picture of a region: terrain glyphs, lettered entity "
            "boxes, mover sweeps. Usage: room view --level <id> "
            "[--rect X Y W H | --around IID] [--cell PX]"
        ),
    )
    room_sub.add_parser(
        "render",
        help=(
            "Read-only: render a level to .svg or .png without launching LDtk "
            "or the game. Usage: room render --level <id> --out /tmp/room.svg"
        ),
    )
    room_sub.add_parser(
        "bundle-debug",
        help=(
            "Read-only: create a .tar.gz containing room_describe.txt/json, "
            "a room render, matching specs, and debug trace JSONs. Usage: "
            "room bundle-debug --level <id> --out /tmp/room_debug.tar.gz"
        ),
    )
    room_sub.add_parser(
        "relationships",
        help=(
            "Read-only: print the authored relationship graph — which entities "
            "point at which, natively (EntityRef) and by string convention. "
            "Usage: room relationships [--ldtk FILE] [--level <id>] "
            "[--format text|json] [--out report.txt]"
        ),
    )
    room_sub.add_parser(
        "compile-spec",
        help=(
            "Compile a compact JSON/RON room edit spec into IntGrid/entity/camera "
            "edits. Usage: room compile-spec specs/foo.json --ldtk sandbox.ldtk --dry-run"
        ),
    )

    # vocabulary {list,check}
    sp_vocab = sub.add_parser(
        "vocabulary",
        help="What can be placed in this world, and what may be said about it",
    )
    vocab_sub = sp_vocab.add_subparsers(dest="vocabulary_action", required=True)
    vocab_sub.add_parser(
        "list",
        help=(
            "Read-only: every placeable entity def, the layers that accept it, "
            "each field's type/default/enum, and a CENSUS of the values the "
            "world already authors — which is the only discoverable source of "
            "truth for the many fields typed `String`. Usage: vocabulary list "
            "[--ldtk FILE] [--identifier ID] [--docs] [--format text|json]"
        ),
    )
    vocab_sub.add_parser(
        "check",
        help=(
            "Read-only: placements that disagree with their siblings — a field "
            "every other placement of that type authors and this one leaves "
            "blank, or an enum value the enum cannot spell. Usage: vocabulary "
            "check [--ldtk FILE] [--level ID] [--format text|json]"
        ),
    )
    sp_vocab.set_defaults(func=cmd_vocabulary)
    sp_room.set_defaults(func=cmd_room)

    return ap


def _leaf_help(ap: argparse.ArgumentParser, argv: list[str]):
    """`(args, rest)` that hand `--help` to the command's own parser.

    The modal parser declares each leaf (`entity move`, `intgrid paint`) with
    no flags, so its own `-h` would print an empty usage line. When the help
    flag follows a complete command, the command's module answers it."""
    flags = {"-h", "--help"}
    if not flags & set(argv):
        return None
    bare = [a for a in argv if a not in flags]
    import contextlib
    import io

    try:
        with contextlib.redirect_stderr(io.StringIO()):
            args, rest = ap.parse_known_args(bare)
    except SystemExit:
        return None
    actions = [v for k, v in vars(args).items() if k.endswith("_action") and isinstance(v, str)]
    if not actions:
        return None
    return args, [*rest, "--help"]


def main(argv: list[str] | None = None) -> int:
    if argv is None:
        argv = sys.argv[1:]
    ap = build_parser()
    # parse_known_args lets us forward leftover flags to the delegated
    # legacy mains without re-declaring every flag here.
    parsed = _leaf_help(ap, argv) or ap.parse_known_args(argv)
    args, rest = parsed
    return args.func(args, rest)


if __name__ == "__main__":
    raise SystemExit(main())
