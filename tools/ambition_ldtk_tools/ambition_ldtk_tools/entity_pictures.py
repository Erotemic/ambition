"""Entity pictures for the LDtk editor: an icon per entity kind, and the art
of each placed character, prop and chest.

One atlas (`editor_art/entity_pictures.png`, beside the worlds; see
`editor_pictures`) serves every world through the `EntityPictures` tileset.

* Every entity kind gets an icon: its palette picture, and the picture a
  point-like kind (a spawn, a switch, a light) draws in the room. A region
  kind (a solid, a zone, water) keeps its rectangle: its box is its meaning.
* `NpcSpawn`, `EnemySpawn`, `BossSpawn`, `Prop` and `ChestSpawn` get a
  `picture` tile field shown as the entity's tile: an idle frame of the
  character its `character_id` names (by the character catalog's sheet), of
  the prop sheet its `kind` names, or of the chest. The field is the editor's
  only: the game does not read it, and this command rewrites it. A placement
  whose art cannot be found keeps its kind's icon.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

from . import room_model
from .editor_pictures import ART_DIR_NAME, REPO, Frames, art_dir
from .ldtk import io, scenery_file
from .ldtk.transaction import Observed
from .ldtk.paths import catalog_text

TILESET = "EntityPictures"
#: uids no world file spends (checked before use): the tileset, then the
#: `picture` field of each kind in `PICTURED`.
TILESET_UID = 6803
PICTURED = {"NpcSpawn": 6804, "EnemySpawn": 6816, "BossSpawn": 6829, "Prop": 6830, "ChestSpawn": 6831}
FIELD = "picture"
#: Kinds that mark a point rather than a region: they draw their picture.
POINT_KINDS = {
    "PlayerStart", "NpcSpawn", "EnemySpawn", "BossSpawn", "PickupSpawn", "ChestSpawn", "GroundItem",
    "Switch", "ShrineSpawn", "PortalGunSpawn", "PogoOrb", "BreakablePogoOrb", "ReboundPad", "Prop",
    "LightSource", "MorphBallSpawn",
}
#: Largest side of a placement's picture in the atlas, in pixels.
PICTURE_MAX = 128
ICON = 48
CHEST_TARGET = "treasure_chest"


#: The word on each kind's icon: short enough to read at palette size, and
#: no two alike.
LABELS = {
    "BlinkWall": "BLNK", "BossSpawn": "BOSS", "BreakablePlatform": "BRK", "BreakablePogoOrb": "BPOG",
    "CameraZone": "CAM", "ChestSpawn": "CHST", "CutsceneTrigger": "CUT", "DamageVolume": "DMG",
    "DebugLabel": "TXT", "EncounterTrigger": "ENC", "EnemySpawn": "FOE", "GravityZone": "GRAV",
    "GroundItem": "ITEM", "HazardBlock": "HAZ", "KinematicPath": "PATH", "LightSource": "LITE",
    "LoadingZone": "EXIT", "LockWall": "LOCK", "MovingPlatform": "MOVE", "NpcSpawn": "NPC",
    "OneWayPlatform": "1WAY", "PickupSpawn": "PICK", "PlayerStart": "P1", "PogoOrb": "POGO",
    "Portal": "PORT", "PortalGunSpawn": "PGUN", "Prop": "PROP", "ReboundPad": "BNCE",
    "SceneryCard": "CARD", "ShrineSpawn": "SHRN", "Solid": "SOLD", "StitchedBoundary": "SEAM",
    "SurfaceChain": "CHN", "SurfaceLoop": "LOOP", "Switch": "SWCH", "WaterVolume": "H2O",
}


def _abbreviation(identifier: str) -> str:
    if identifier in LABELS:
        return LABELS[identifier]
    words = re.findall(r"[A-Z][a-z]*", identifier) or [identifier]
    if len(words) == 1:
        return words[0][:3].upper()
    return "".join(word[0] for word in words[:3]).upper()


def _icon(identifier: str, colour: str):
    from PIL import Image, ImageDraw, ImageFont

    image = Image.new("RGBA", (ICON, ICON))
    draw = ImageDraw.Draw(image)
    draw.rounded_rectangle((1, 1, ICON - 2, ICON - 2), radius=9, fill=colour, outline=(255, 255, 255, 220), width=2)
    text = _abbreviation(identifier)
    try:
        font = ImageFont.truetype("DejaVuSans-Bold.ttf", {1: 18, 2: 18, 3: 14}.get(len(text), 11))
    except OSError:
        font = ImageFont.load_default()
    box = draw.textbbox((0, 0), text, font=font)
    draw.text(((ICON - (box[2] - box[0])) / 2 - box[0], (ICON - (box[3] - box[1])) / 2 - box[1]), text,
              font=font, fill="white", stroke_width=2, stroke_fill=(0, 0, 0, 160))
    return image


def _fit(image):
    from PIL import Image

    box = image.getbbox()
    if box is not None:
        image = image.crop(box)
    scale = min(1.0, PICTURE_MAX / max(image.width, image.height))
    if scale < 1:
        image = image.resize((max(1, round(image.width * scale)), max(1, round(image.height * scale))), Image.LANCZOS)
    return image


class Catalog:
    """Character id -> the sheet target the game draws it with."""

    def __init__(self):
        # Only each row's `manifest` is read, so a scan of the `characters` map
        # serves (the RON reader is not in the sprite renderer's interpreter).
        text = catalog_text(REPO / "game" / "ambition_content" / "assets" / "data" / "character_catalog.ron")
        section = text[text.index("\n    characters: {"):]
        starts = list(re.finditer(r'^        "([A-Za-z0-9_]+)": *\(', section, re.M))
        self.manifests = {}
        for here, after in zip(starts, [*starts[1:], None]):
            row = section[here.end(): after.start() if after else len(section)]
            found = re.search(r'^            manifest: *"([^"]+)"', row, re.M)
            if found:
                self.manifests[here.group(1)] = found.group(1)

    def target(self, character: str | None) -> str | None:
        manifest = self.manifests.get(character or "")
        if not manifest:
            return None
        return Path(manifest).name.removesuffix(".ron").removesuffix("_spritesheet")


class Atlas:
    """Pictures packed in shelves; each one keyed, drawn once."""

    def __init__(self, width: int = 2048):
        self.width = width
        self.items: dict[str, tuple] = {}
        self.x = self.y = self.shelf = 0
        self.images = []

    def add(self, key: str, image) -> dict:
        if key not in self.items:
            if self.x + image.width > self.width:
                self.x, self.y, self.shelf = 0, self.y + self.shelf + 1, 0
            self.items[key] = (self.x, self.y, image.width, image.height)
            self.images.append((image, (self.x, self.y)))
            self.x += image.width + 1
            self.shelf = max(self.shelf, image.height)
        x, y, w, h = self.items[key]
        return {"tilesetUid": TILESET_UID, "x": x, "y": y, "w": w, "h": h}

    def save(self, path: Path) -> tuple[int, int]:
        from PIL import Image

        height = self.y + self.shelf + 1
        sheet = Image.new("RGBA", (self.width, height))
        for image, at in self.images:
            sheet.paste(image, at)
        path.parent.mkdir(parents=True, exist_ok=True)
        sheet.save(path, optimize=True)
        return self.width, height


def _taken(project: dict, uids) -> list[int]:
    text = json.dumps(project)
    return [uid for uid in uids if re.search(rf'"(uid|[A-Za-z]+Uid)": {uid}\b', text)]


def _tileset_def(width: int, height: int) -> dict:
    return {"__cWid": width // 16, "__cHei": height // 16, "identifier": TILESET, "uid": TILESET_UID,
            "relPath": f"../{ART_DIR_NAME}/entity_pictures.png", "embedAtlas": None, "pxWid": width, "pxHei": height,
            "tileGridSize": 16, "spacing": 0, "padding": 0, "tags": [], "tagsSourceEnumUid": None, "enumTags": [],
            "customData": [], "savedSelections": [], "cachedPixelData": None}


def _field_def(template: dict, uid: int) -> dict:
    return dict(template, identifier=FIELD, uid=uid, __type="Tile", type="F_Tile", canBeNull=True,
                doc="Editor picture, drawn by scripts/regen/editor_pictures.sh. The game does not read it.",
                editorDisplayMode="EntityTile", editorAlwaysShow=False, editorShowInWorld=True,
                defaultOverride=None, useForSmartColor=False, searchable=False, tilesetUid=TILESET_UID,
                regex=None, acceptFileTypes=None, min=None, max=None)


def _picture_key(identifier: str, fields: dict, catalog: Catalog) -> tuple[str, str] | None:
    """`(target, category)` of the art one placement shows."""
    if identifier in ("NpcSpawn", "EnemySpawn", "BossSpawn"):
        for name in (fields.get("character_id"), fields.get("name"), fields.get("brain")):
            target = catalog.target(name)
            if target:
                return target, "characters"
        return None
    if identifier == "Prop" and fields.get("kind"):
        return str(fields["kind"]), "props"
    if identifier == "ChestSpawn":
        return str(fields.get("look") or CHEST_TARGET), "props"
    return None


def entities(worlds: Path, only_worlds: list[str]) -> int:
    from .edit.visual_manifest import DEFAULT_ICON_COLORS

    catalog = Catalog()
    frames = Frames()
    atlas = Atlas()
    paths = [p for p in sorted(worlds.glob("*.ldtk")) if not only_worlds or p.stem in only_worlds]
    observed = {path: Observed([path, scenery_file.path_for(path)]) for path in paths}
    projects = {path: room_model.editable(path) for path in paths}  # this pass writes each entity's picture
    kinds = sorted({ed["identifier"] for project in projects.values() for ed in project["defs"]["entities"]})
    icons = {kind: atlas.add(f"icon:{kind}", _icon(kind, "#%02x%02x%02x" % DEFAULT_ICON_COLORS.get(kind, (100, 116, 139))))
             for kind in kinds}
    missing: dict[str, int] = {}
    pictures: dict[tuple, dict | None] = {}

    def picture(key):
        if key not in pictures:
            target, category = key
            try:
                pictures[key] = atlas.add(f"{category}:{target}", _fit(frames.frame(target, category)))
            except (ValueError, KeyError, OSError, StopIteration) as error:
                missing[target] = missing.get(target, 0) + 1
                pictures[key] = None
                if len(missing) <= 5:
                    print(f"  no art for {category} {target}: {error}")
        return pictures[key]

    plan = {}
    for path, project in projects.items():
        for level in project["levels"]:
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    if entity["__identifier"] in PICTURED:
                        fields = {f["__identifier"]: f.get("__value") for f in entity.get("fieldInstances") or []}
                        key = _picture_key(entity["__identifier"], fields, catalog)
                        plan[id(entity)] = picture(key) if key else None
    picture(("player_robot_v3", "characters"))
    out = art_dir(worlds) / "entity_pictures.png"
    width, height = atlas.save(out)
    print(f"atlas {out}: {len(atlas.items)} pictures, {width}x{height}")

    for path, project in projects.items():
        taken = _taken(project, [TILESET_UID, *PICTURED.values()])
        own = {ts["uid"] for ts in project["defs"]["tilesets"] if ts["identifier"] == TILESET}
        own |= {f["uid"] for ed in project["defs"]["entities"] for f in ed["fieldDefs"] if f["identifier"] == FIELD}
        if set(taken) - own:
            raise SystemExit(f"{path.name}: uids {sorted(set(taken) - own)} are taken; choose others in entity_pictures.py")
        tilesets = [ts for ts in project["defs"]["tilesets"] if ts["identifier"] != TILESET]
        project["defs"]["tilesets"] = [*tilesets, _tileset_def(width, height)]
        for ed in project["defs"]["entities"]:
            kind = ed["identifier"]
            # The player's start shows the player.
            shown = (picture(("player_robot_v3", "characters")) if kind == "PlayerStart" else None) or icons[kind]
            ed["uiTileRect"] = shown
            if kind in POINT_KINDS:
                ed.update(renderMode="Tile", tilesetId=TILESET_UID, tileRect=shown, tileRenderMode="FitInside")
            if kind in PICTURED:
                template = ed["fieldDefs"][0] if ed["fieldDefs"] else None
                ed["fieldDefs"] = [f for f in ed["fieldDefs"] if f["identifier"] != FIELD]
                if template is not None:
                    ed["fieldDefs"].append(_field_def(template, PICTURED[kind]))
        for level in project["levels"]:
            for layer in level.get("layerInstances") or []:
                for entity in layer.get("entityInstances") or []:
                    if entity["__identifier"] not in PICTURED:
                        continue
                    fields = [f for f in entity.get("fieldInstances") or [] if f["__identifier"] != FIELD]
                    rect = plan.get(id(entity))
                    fields.append({"__identifier": FIELD, "__type": "Tile", "__value": rect, "__tile": rect,
                                   "defUid": PICTURED[entity["__identifier"]], "realEditorValues": []})
                    entity["fieldInstances"] = fields
        with observed[path].writing():
            io.write_project(path, project)
        print(f"{path.name}: entity pictures set")
    if missing:
        print(f"{sum(missing.values())} placements of {len(missing)} targets keep their kind's icon (no published art here)")
    return 0
