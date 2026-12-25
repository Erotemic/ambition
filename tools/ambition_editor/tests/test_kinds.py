"""Music, sound, fonts and worlds index from the selected library and pack, and never block each other."""

import json
import struct
import sys
from pathlib import Path
from types import SimpleNamespace

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from asset_index import breakable_sounds, kinds, reviews
from asset_index.scan import HashCache


def write_bank(path: Path, clips: dict[str, bytes]) -> None:
    """A version 1 `AMBNDSFX` bank, as `tools/ambition_sfx_pack/pack.py` writes it."""
    names = list(clips)
    entries_at = 40
    payloads_at = entries_at + 64 * len(names)
    offset, table, payload = payloads_at, b"", b""
    for name in names:
        data = clips[name]
        table += struct.pack("<QQIBBHIIfffI16s", 0, offset, len(data), 1, 2, 0, 48000, 500, 0.0, -6.0, -18.0, 0, b"")
        payload += data
        offset += len(data)
    names_blob = b"".join(struct.pack("<H", len(n.encode())) + n.encode() for n in names)
    header = struct.pack("<8sIIQQQ", b"AMBNDSFX", 1, len(names), entries_at, payloads_at, payloads_at + len(payload))
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(header + table + payload + names_blob)


def test_breakable_sounds_follow_the_look_and_each_placement_override(tmp_path):
    pack = tmp_path / "pack"
    pack.mkdir()
    (pack / "pack.ron").write_text('''(id: "fixture", sources: [
        (schema: "fracture_materials", path: "profiles.ron"),
        (schema: "prop_sheets", path: "props.ron"),
    ])''')
    (pack / "profiles.ron").write_text('''(
        profiles: {
            "wood": (light: Some("wood.tap"), destroyed: Some("wood.break"),
                     cut: Some("wood.cut"), landing: Some("wood.land")),
            "stone": (destroyed: Some("stone.break")),
        },
        look_defaults: {"sign": "wood", "unplaced": "wood"},
        look_styles: {"sign": Sever},
    )''')
    (pack / "props.ron").write_text('{"sign": (sheet: Some("shop_sign")), "unplaced": ()}')

    def entity(entity_kind, ident, **fields):
        return {"__identifier": entity_kind, "iid": ident,
                "fieldInstances": [{"__identifier": name, "__value": value} for name, value in fields.items()]}

    world = pack / "level.ldtk"
    world.write_text(json.dumps({"levels": [
        {"identifier": "street", "layerInstances": [{"entityInstances": [
            entity("Prop", "wood-sign", kind="sign", breakable=True, max_hp=2),
            entity("Prop", "stone-sign", kind="sign", breakable=True, material="stone", fracture_style="ParticlesOnly"),
            entity("Prop", "inert-sign", kind="sign", breakable=False),
            entity("BreakablePlatform", "floor", trigger="OnStand"),
        ]}]},
    ]}))
    rooms = kinds._read_ldtk_rooms(world)
    assets = {f"sheet:{look}": {"display": look} for look in ("shop_sign", "unplaced")}
    items = {"world:level": {"id": "world:level", "kind": "world", "details": {"rooms": rooms}},
             "sfx:wood.cut": {"kind": "sfx"},
             "sfx:stone.break.01": {"kind": "sfx"}, "sfx:stone.break.02": {"kind": "sfx"}}
    index = SimpleNamespace(sheet=lambda look: f"sheet:{look}" if f"sheet:{look}" in assets else None)

    breakable_sounds.attach(tmp_path, pack, assets, items, index, {})

    def cues(row):
        return {cue["event"]: cue["id"] for cue in row["cues"]}

    cut, override, floor = rooms[0]["breakable_sounds"]
    assert cut["placements"] == ["wood-sign"]
    assert cut["asset"] == "sheet:shop_sign"
    assert cues(cut) == {"Light hit": "sfx:wood.tap", "Heavy hit": "sfx:wood.tap",
                         "Cut": "sfx:wood.cut", "Break": "sfx:wood.break", "Fragment landing": "sfx:wood.land"}
    assert cut["cues"][0]["path"] == "pack/profiles.ron"
    assert override["placements"] == ["stone-sign"]
    assert cues(override) == {"Break (take 1)": "sfx:stone.break.01", "Break (take 2)": "sfx:stone.break.02"}
    assert cues(floor) == {"Break": "sfx:hit.impact.heavy", "Stand-collapse warning": "sfx:world.stone.strain"}
    assert len(assets["sheet:shop_sign"]["breakable_sounds"]) == 2
    assert assets["sheet:unplaced"]["breakable_sounds"][0]["rooms"] == []
    assert items["sfx:wood.cut"]["breakable_assets"] == [{"id": "sheet:shop_sign", "display": "shop_sign"}]


def game(tmp_path: Path) -> Path:
    library = tmp_path / "game/ambition_content_library"
    (library / "library.json").write_text(json.dumps({
        "schema": "ambition.content_library.v1", "id": "fixture", "version": "1",
        "asset_roots": {"generated": "generated/runtime"}, "publication": "generated/art_publication",
        "producers": {
            "music": {"tool": "music_tool", "registry": "audio/music_registry.ron", "roots": ["audio/music"]},
            "sfx": {"tool": "sfx_tool", "roots": ["audio/sfx.bank"]},
            "fonts": {"tool": "font_download", "policy": "authored/fonts.json", "roots": ["fonts"]}}}))
    runtime = library / "generated/runtime"
    (runtime / "audio").mkdir(parents=True)
    (runtime / "audio/music_registry.ron").write_text('(tracks: [\n(id: "theme", display_name: "Main Theme"),\n(id: "gone", display_name: "Gone"),\n])')
    (runtime / "audio/music/generated/theme").mkdir(parents=True)
    (runtime / "audio/music/generated/theme/full.ogg").write_bytes(b"OggS theme")
    scores = tmp_path / "tools/music_tool/scores/active"
    scores.mkdir(parents=True)
    (scores / "sketch.music.yaml").write_text("schema: music\n")
    (scores / "theme.music.yaml").write_text("""schema: music
title: Main Theme
description: The hub's morning theme.
notes:
- Kept the original melody.
- Lowered the bass an octave.
tempo: {bpm: 96}
meter: {beats_per_bar: 3, beat_unit: 4}
sections: [{name: intro}, {name: main}]
instruments:
- {name: lead, group: lead, program: clean_guitar, instrument_backend: {kind: sfz, library_ref: guitar.archtop}}
- {name: pad, group: pad, instrument_backend: {kind: surge, patch: Pads/Glass}}
- {name: drums, group: drums, program: standard, is_drum: true}
""")
    write_bank(runtime / "audio/sfx.bank", {"ui.click": b"OggS click"})
    sounds = tmp_path / "tools/sfx_tool/sounds/active"
    sounds.mkdir(parents=True)
    (sounds / "ui.click.sfx.yaml").write_text("duration_ms: 500\nlayers:\n- name: tick\n")
    (sounds / "ui.unpacked.sfx.yaml").write_text("duration_ms: 100\n")
    (library / "authored").mkdir()
    (library / "authored/fonts.json").write_text(json.dumps([{"name": "Mono", "license_name": "OFL", "extracts": [["a.ttf", "Mono.ttf"], ["b.ttf", "Missing.ttf"]]}]))
    (runtime / "fonts").mkdir()
    (runtime / "fonts/Mono.ttf").write_bytes(b"font")
    pack = tmp_path / "game/pack"
    (pack / "worlds").mkdir(parents=True)
    (pack / "worlds/hub.ldtk").write_text(json.dumps({"levels": [{"identifier": "lobby", "pxWid": 320, "pxHei": 180,
        "fieldInstances": [{"__identifier": "music_track", "__value": "theme"}, {"__identifier": "parallax_theme", "__value": "dawn"}]}]}))
    return pack


def test_each_kind_reports_what_exists_what_is_missing_and_where_it_is_used(tmp_path):
    pack = game(tmp_path)
    (tmp_path / "scripts/regen").mkdir(parents=True)
    (tmp_path / "scripts/regen/sfx.sh").touch()
    out = tmp_path / "out"
    result = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    items = result["items"]
    assert items["music:theme"]["state"] == "present"
    score = items["music:theme"]["score"]
    assert score["description"] == "The hub's morning theme." and score["notes"][1] == "Lowered the bass an octave."
    assert (score["bpm"], score["meter"], score["sections"]) == (96, "3/4", ["intro", "main"])
    assert [(i["sound"], i["source"]) for i in score["instruments"]] == [
        ("guitar.archtop", "sampled (SFZ)"), ("Pads/Glass", "synth (Surge XT)"), ("standard", "drum kit (General MIDI)")]
    assert items["music:gone"]["state"] == "missing" and items["music:gone"]["fix"]
    assert items["music:sketch"]["state"] == "missing" and "newer than the last music publish" in items["music:sketch"]["reasons"][0]
    assert items["sfx:ui.click"]["state"] == "present"
    assert (out / items["sfx:ui.click"]["media"]["href"]).read_bytes() == b"OggS click"
    assert items["sfx:ui.unpacked"]["state"] == "missing"
    # Every item with a source names the command that remakes it alone, current or not.
    assert items["sfx:ui.click"]["regen"] == "./scripts/regen/sfx.sh --force --cue ui.click"
    assert items["font:Mono.ttf"]["regen"].endswith("fonts --force")
    assert items["font:Mono.ttf"]["state"] == "present" and items["font:Missing.ttf"]["state"] == "missing"
    assert items["world:hub"]["details"]["rooms"][0]["music_track"] == "theme"
    assert items["music:theme"]["related"] == ["world:hub"]
    assert all(not row["notices"] for row in result["kinds"].values())


@pytest.mark.parametrize("has_version", [False, True])
def test_an_unpublished_music_player_uses_the_full_mix(tmp_path, monkeypatch, has_version):
    pack = game(tmp_path)
    previews = tmp_path / "tools/music_tool/generated/sketch/latest/preview"
    previews.mkdir(parents=True)
    (previews / "sketch_abc.audition_stem_cello.ogg").write_bytes(b"OggS stem")
    mix = previews / "sketch_abc.full_soundtrack_preview.ogg"
    mix.write_bytes(b"OggS mix")
    if has_version:
        version = SimpleNamespace(preview_path=mix, is_latest=True, preview_sha256="p1",
                                  version_id="abc:p1", render_hash="abc", generated_at=100)
        monkeypatch.setattr(kinds, "_render_versions", lambda *_: {"sketch": [version]})
        monkeypatch.setattr(kinds, "music_reviews_module",
                            lambda *_: SimpleNamespace(ISSUE_TAGS=[], MIN_SCORE=1, MAX_SCORE=10))
    out = tmp_path / "out"
    catalog = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    media = catalog["items"]["music:sketch"]["media"]
    assert media["unpublished"]
    assert (out / media["href"]).resolve() == mix
    assert media.get("rendered_at") == (100 if has_version else None)


def test_the_game_mix_and_the_newest_music_preview_keep_their_own_render_dates(tmp_path, monkeypatch):
    pack = game(tmp_path)
    script = tmp_path / "scripts/regen/music.sh"
    script.parent.mkdir(parents=True)
    script.touch()
    out = tmp_path / "out"
    audio = tmp_path / "game/ambition_content_library/generated/runtime/audio/music/generated/theme/full.ogg"
    preview = tmp_path / "theme-new.ogg"
    preview.write_bytes(b"OggS next mix")
    older_preview = tmp_path / "theme-older.ogg"
    older_preview.write_bytes(b"OggS first mix")
    hashes = HashCache(out / "hashes.json")
    previous = SimpleNamespace(preview_path=audio, preview_sha256=hashes.digest(audio), is_latest=False,
                               version_id="before:p1", render_hash="before", generated_at=100)
    newest = SimpleNamespace(preview_path=preview, preview_sha256=hashes.digest(preview), is_latest=True,
                             version_id="after:p2", render_hash="after", generated_at=200)
    older = SimpleNamespace(preview_path=older_preview, preview_sha256=hashes.digest(older_preview), is_latest=False,
                            version_id="older:p3", render_hash="older", generated_at=50)
    monkeypatch.setattr(kinds, "_render_versions", lambda *_: {"theme": [newest, previous, older]})
    monkeypatch.setattr(kinds, "music_reviews_module",
                        lambda *_: SimpleNamespace(ISSUE_TAGS=[], MIN_SCORE=1, MAX_SCORE=10))

    items = kinds.collect(tmp_path, out, hashes, pack=pack, log=lambda _m: None)["items"]
    theme = items["music:theme"]
    assert theme["state"] == "present"
    assert theme["fix"] == "./scripts/regen/music.sh --cue theme"
    assert theme["regen"] == "./scripts/regen/music.sh --force --cue theme"
    assert theme["media"]["rendered_at"] == 100
    assert theme["modified"] == {"at": 200, "source": "Music render"}
    assert theme["media"]["render_hash"] == "before"
    assert [(t["roles"], t["rendered_at"]) for t in theme["review_targets"]] == [
        (["what the game plays"], 100), (["newest render"], 200),
    ]
    retained, = theme["older_renders"]
    assert retained["rendered_at"] == 50
    assert (out / retained["href"]).resolve() == older_preview


def publish(library: Path, members: dict[str, bytes], roots: list[str]) -> None:
    """An accepted publication holding `members`, owning `roots`."""
    import hashlib
    store = library / "generated/art_publication"
    key = "b" * 64
    value = {"schema": "ambition.art_publication.v1", "bundles": {"producer:fixture": key}, "roots": roots,
             "files": {logical: {"path": f"bundles/{key}/{logical}", "sha256": hashlib.sha256(data).hexdigest(),
                                 "role": "runtime", "tier": "full"} for logical, data in members.items()}}
    value["generation"] = hashlib.sha256(json.dumps(value, sort_keys=True, separators=(",", ":")).encode()).hexdigest()
    for logical, data in members.items():
        (store / "bundles" / key / logical).parent.mkdir(parents=True, exist_ok=True)
        (store / "bundles" / key / logical).write_bytes(data)
    (store / "published.json").write_text(json.dumps(value))


def test_published_only_media_resolve_and_a_shadowed_workspace_copy_says_so(tmp_path):
    """The inspector reads the selected file set the game reads: a track, a
    bank and a font that exist only in the accepted publication are present,
    and a loose copy under a root the publication owns is shown as a
    workspace product the game does not select."""
    pack = game(tmp_path)
    library = tmp_path / "game/ambition_content_library"
    runtime = library / "generated/runtime"
    bank = (runtime / "audio/sfx.bank").read_bytes()
    publish(library, {
        "audio/music_registry.ron": (runtime / "audio/music_registry.ron").read_bytes(),
        "audio/music/generated/theme/full.ogg": b"OggS published theme",
        "audio/sfx.bank": bank,
        "fonts/Mono.ttf": b"published font",
    }, roots=["audio", "fonts"])
    for loose in ("audio/music_registry.ron", "audio/music/generated/theme/full.ogg", "audio/sfx.bank", "fonts/Mono.ttf"):
        (runtime / loose).unlink()
    (runtime / "fonts/Stray.ttf").write_bytes(b"a loose copy")
    out = tmp_path / "out"
    result = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    items = result["items"]
    assert items["music:theme"]["state"] == "present"
    assert (out / items["music:theme"]["media"]["href"]).read_bytes() == b"OggS published theme"
    assert items["sfx:ui.click"]["state"] == "present"
    assert items["font:Mono.ttf"]["state"] == "present"
    assert (out / items["font:Mono.ttf"]["media"]["href"]).read_bytes() == b"published font"
    stray = items["font:Stray.ttf"]
    assert stray["details"]["selected"] is False and any("does not select" in reason for reason in stray["reasons"])
    assert all(not row["notices"] for row in result["kinds"].values())


def test_a_failing_kind_is_a_notice_and_the_others_still_index(tmp_path):
    pack = game(tmp_path)
    (tmp_path / "game/ambition_content_library/generated/runtime/audio/sfx.bank").write_bytes(b"not a bank")
    out = tmp_path / "out"
    result = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    assert result["kinds"]["sfx"]["notices"]
    assert result["items"]["music:theme"]["state"] == "present"


def test_a_review_of_an_item_records_the_bytes_it_reviewed(tmp_path):
    pack = game(tmp_path)
    out = tmp_path / "out"
    catalog = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    subjects = reviews.all_subjects(catalog)
    assert "music:theme" not in subjects  # a music version is a render of the music tool
    assert [Path(path).name for path, _ in catalog["items"]["sfx:ui.click"]["version_files"]] == ["ui.click.ogg"]  # its clip, not the bank
    font = next(key for key in subjects if key.startswith("font:") and catalog["items"][key]["version_files"])
    version = subjects[font]["version_id"]
    reviews.save(tmp_path, catalog, {"id": font, "version_id": version, "score": 7, "issues": ["legibility"]})
    path = tmp_path / catalog["items"][font]["version_files"][0][0]
    path.write_bytes(path.read_bytes() + b"changed")
    with pytest.raises(reviews.ConflictError):
        reviews.save(tmp_path, catalog, {"id": font, "version_id": version, "score": 8})
    later = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    assert reviews.snapshot(tmp_path, later)["reviews"][0]["relation"] == "older"


def test_a_music_id_counts_as_used_only_where_the_line_names_music(tmp_path):
    import subprocess
    (tmp_path / "game").mkdir(exist_ok=True)
    (tmp_path / "game/moves.ron").write_text('clip: "theme",\n')
    (tmp_path / "game/rooms.ron").write_text('music_track: "theme",\n')
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    subprocess.run(["git", "add", "game"], cwd=tmp_path, check=True)
    uses = __import__("collections").defaultdict(list)
    kinds.text_uses(tmp_path, [{"id": "music:theme", "kind": "music", "name": "theme"}], uses)
    assert [row["file"] for row in uses["music:theme"]] == ["game/rooms.ron"]


def test_the_content_binary_is_rebuilt_only_when_a_rust_source_is_newer(tmp_path, monkeypatch):
    import os
    from asset_index import sources
    binary = tmp_path / "target/debug/ambition_content_check"
    binary.parent.mkdir(parents=True)
    binary.write_text("old binary")
    source = tmp_path / "crates/schema/src/lib.rs"
    source.parent.mkdir(parents=True)
    source.write_text("pub struct Tactics;")
    os.utime(binary, (1, 1))
    assert sources.newer_source(tmp_path, binary) == source
    os.utime(binary, None)
    os.utime(source, (1, 1))
    assert sources.newer_source(tmp_path, binary) is None


def test_the_newer_of_the_release_and_debug_binaries_is_used(tmp_path, monkeypatch):
    import os
    from asset_index import sources
    monkeypatch.delenv("AMBITION_ART_CONTENT_BIN", raising=False)
    assert sources.default_binary(tmp_path) == tmp_path / "target/release/ambition_content_check"
    for profile, when in (("release", 100), ("debug", 200)):
        path = tmp_path / "target" / profile / "ambition_content_check"
        path.parent.mkdir(parents=True)
        path.write_text(profile)
        os.utime(path, (when, when))
    assert sources.default_binary(tmp_path).parent.name == "debug"
    os.utime(tmp_path / "target/release/ambition_content_check", (300, 300))
    assert sources.default_binary(tmp_path).parent.name == "release"


def test_a_music_review_from_the_page_rates_only_an_offered_unchanged_render(tmp_path, monkeypatch):
    from types import SimpleNamespace
    import pytest
    from asset_index import music_review
    saved = []
    version = SimpleNamespace(cue_id="theme", render_hash="abc", preview_sha256="p1", version_id="abc:p1")
    earlier = SimpleNamespace(cue_id="theme", render_hash="abc", preview_sha256="p2", version_id="abc:p2")
    class Store:
        def __init__(self, tool): pass
        def save(self, v, **fields):
            saved.append((v, fields))
            return SimpleNamespace(path=tmp_path / f"tools/music/reviews/music/theme/abc--{v.preview_sha256}.review.yaml",
                                   data={"current": {"score": fields["score"], "label": "Strong", "notes": fields["notes"], "issues": fields["issues"], "reviewed_at": "now"},
                                         "subject": {"score_sha256_at_review": "s"}})
    module = SimpleNamespace(discover_render_versions=lambda *a, **k: [version, earlier], ReviewStore=Store)
    monkeypatch.setattr(music_review, "music_reviews_module", lambda tool: module)
    item = {"id": "music:theme", "kind": "music", "details": {"music_tool": "tools/music", "folder": "theme"},
            "review_targets": [{"version_id": "abc:p1", "render_hash": "abc", "preview_sha256": "p1", "roles": ["what the game plays"]}],
            "older_renders": [{"version_id": "abc:p2", "render_hash": "abc", "preview_sha256": "p2", "roles": []}]}
    catalog = {"items": {"music:theme": item}}
    result = music_review.save(tmp_path, catalog, {"item": "music:theme", "version_id": "abc:p1", "score": 7.5, "notes": "Good", "issues": ["mix-master"]})
    assert result["review"]["score"] == 7.5 and saved[0][1]["issues"] == ["mix-master"]
    edit = music_review.save(tmp_path, catalog, {"item": "music:theme", "version_id": "abc:p2", "score": 8, "notes": "Earlier mix"})
    assert edit["path"] != result["path"]
    assert saved[1][0] is earlier and saved[1][1]["notes"] == "Earlier mix"
    with pytest.raises(ValueError):
        music_review.save(tmp_path, catalog, {"item": "music:theme", "version_id": "other", "score": 5})
    earlier.preview_sha256 = "rerendered"
    with pytest.raises(LookupError):
        music_review.save(tmp_path, catalog, {"item": "music:theme", "version_id": "abc:p2", "score": 5})


def test_a_world_page_has_a_map_and_room_previews(tmp_path, monkeypatch):
    tool = Path(__file__).resolve().parents[2] / "ambition_ldtk_tools"
    monkeypatch.syspath_prepend(str(tool))
    pack = game(tmp_path)
    out = tmp_path / "out"
    world = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)["items"]["world:hub"]
    preview = world["preview"]
    assert (out / preview["world"]).read_text().startswith("<svg")
    assert (out / preview["rooms"]["lobby"]).is_file()
    assert preview["bounds"][2] == 320 + 2 * kinds._MARGIN
    assert world["details"]["rooms"][0]["at"] == [0, 0]


def test_music_added_dates_follow_score_history_in_its_own_repository(tmp_path):
    import os
    import subprocess

    pack = game(tmp_path)
    tool = tmp_path / "tools/music_tool"
    def git(*args, date=None):
        env = dict(os.environ, GIT_AUTHOR_NAME="Fixture", GIT_AUTHOR_EMAIL="fixture@example.com",
                   GIT_COMMITTER_NAME="Fixture", GIT_COMMITTER_EMAIL="fixture@example.com")
        if date:
            env.update(GIT_AUTHOR_DATE=date, GIT_COMMITTER_DATE=date)
        return subprocess.run(["git", "-C", str(tool), *args], env=env, check=True, capture_output=True, text=True)

    git("init")
    old = tool / "scores/archive/theme.music.yaml"
    old.parent.mkdir()
    (tool / "scores/active/theme.music.yaml").rename(old)
    git("add", "scores/archive/theme.music.yaml")
    git("commit", "-m", "Add theme", date="2025-02-01T10:00:00+00:00")
    git("add", "scores/active/sketch.music.yaml")
    git("commit", "-m", "Add sketch", date="2025-03-01T10:00:00+00:00")
    git("mv", "scores/archive/theme.music.yaml", "scores/active/theme.music.yaml")
    git("commit", "-m", "Activate theme", date="2025-04-01T10:00:00+00:00")
    theme = tool / "scores/active/theme.music.yaml"
    theme.write_text(theme.read_text() + "# A later edit.\n")
    git("add", "scores/active/theme.music.yaml")
    git("commit", "-m", "Edit theme", date="2025-05-01T10:00:00+00:00")
    (tool / "scores/active/uncommitted.music.yaml").write_text("title: New idea\n")
    out = tmp_path / "out"
    indexed = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)["items"]
    assert indexed["music:theme"]["added_at"] == "2025-02-01T10:00:00+00:00"
    assert indexed["music:sketch"]["added_at"] == "2025-03-01T10:00:00+00:00"
    assert indexed["music:uncommitted"]["added_at"] is None
    assert indexed["music:gone"]["added_at"] is None
    # The move out of the archive is not a change; the later edit is.
    assert indexed["music:theme"]["changed_at"] == "2025-05-01T10:00:00+00:00"
    assert [row["kind"] for row in indexed["music:theme"]["score_history"]] == ["added", "moved", "revised"]
    assert indexed["music:sketch"]["changed_at"] == "2025-03-01T10:00:00+00:00"
    assert indexed["music:uncommitted"]["score_history"] == []


def test_music_without_git_history_still_indexes_with_unknown_added_dates(tmp_path):
    pack = game(tmp_path)
    out = tmp_path / "out"
    result = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)
    assert result["items"]["music:theme"]["added_at"] is None
    assert result["items"]["music:theme"]["score"]["title"] == "Main Theme"


def test_a_scores_own_records_date_it_without_git_history(tmp_path):
    pack = game(tmp_path)
    theme = tmp_path / "tools/music_tool/scores/active/theme.music.yaml"
    text = theme.read_text()
    assert "\ntitle: Main Theme\n" in text, "the premise: the fixture score's title line"
    theme.write_text(text.replace("\ntitle: Main Theme\n", "\ntitle: Main Theme\n"
        "created: {at: '2025-01-02T03:04:05+00:00', by: 'GPT-5.6', basis: unsigned, commit: 'ambition@abc'}\n"
        "composed: {at: '2025-06-07T08:09:10+00:00', by: 'Claude Opus 5.5', basis: declared, commit: 'm@def'}\n", 1))
    out = tmp_path / "out"
    item = kinds.collect(tmp_path, out, HashCache(out / "hashes.json"), pack=pack, log=lambda _m: None)["items"]["music:theme"]
    assert (item["added_at"], item["added_by"], item["added_exact"]) == ("2025-01-02T03:04:05+00:00", "GPT-5.6", True)
    assert (item["composed_at"], item["composed_by"], item["composed_recorded"]) == ("2025-06-07T08:09:10+00:00", "Claude Opus 5.5", True)
    assert item["changed_at"] is None  # recent changes stay Git's to say
