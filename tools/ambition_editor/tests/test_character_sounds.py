import subprocess

from asset_index import character_sounds


def _write(root, rel, text):
    path = root / rel
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text)


def test_a_sound_belongs_to_the_character_whose_content_or_script_names_it(tmp_path):
    pack = tmp_path / "game/demo/assets"
    _write(pack, "data/character_catalog.ron", '''(
    autonomous_profiles: { "brawler": (cues: (notice: Some("ui.beep"))) },
    characters: {
        "npc_rex": (display_name: "Rex", cues: (notice: Some("rex.notice"))),
        "polygon": (display_name: "Polygon"),
        "medic": (display_name: "The Medic"),
        "npc_car": (display_name: "A New Car"),
        "npc_dog": (display_name: "Dog", petting: Some((sound: Some("dog.woof")))),
    },
)''')
    _write(pack, "data/movesets/polygon.ron", '''(entities: [(id: "polygon", contracts: (moveset: Some((moves: [
        (id: "slam", windows: [(volumes: [(hit_sfx: Some("rock.hit"))])]),
        (id: "jab", windows: [(volumes: [(hit_sfx: Some("fist.hit"))])]),
    ]))))])''')
    _write(pack, "data/movesets/medic.ron", '''(entities: [(id: "medic", contracts: (
        borrows: Some((archetype: "polygon")),
        moveset: Some((moves: [(id: "jab", cue: "medic.jab")])),
    ))])''')
    _write(pack, "data/boss_profiles.ron", '''{
    "car": (id: "car", character: "npc_car", attack_pattern: Scripted(phase1: (steps: [
        Telegraph(profile: Special("car_charge"), telegraph: Some((pose: None, cue: Some("car.rev")))),
    ]))),
}''')
    _write(pack, "data/dialogue_voiceprints.ron", '''[
    (cue: "blip.rex", exact: ["rex"]),
    (cue: "blip.medic", exact: ["nurse"], aliases: ["medic"]),
]''')
    _write(pack, "audio/sfx_registry.ron", '[(id: Some("dog.woof"), waveform: Square)]')
    _write(tmp_path, "game/demo/rhai/car.rhai", '''fn declare() { #{ handlers: [#{
    key: "perform", trigger: #{ port: "boss_conduct", selector: "car" } }] } }
fn perform() { sound("car.horn") }''')
    subprocess.run(["git", "init", "-q"], cwd=tmp_path, check=True)
    subprocess.run(["git", "add", "game"], cwd=tmp_path, check=True)
    names = ["ui.beep", "rex.notice", "rock.hit", "fist.hit", "medic.jab", "car.rev", "car.horn", "blip.rex", "blip.medic"]
    items = {f"sfx:{n}": {"id": f"sfx:{n}", "kind": "sfx", "name": n} for n in names}
    identities = {f"demo:{cid}": {"id": cid, "display": display} for cid, display in
                  [("npc_rex", "Rex"), ("polygon", "Polygon"), ("medic", "The Medic"), ("npc_car", "A New Car"), ("npc_dog", "Dog")]}

    character_sounds.attach(tmp_path, pack, identities, items, character_sounds.procedural_sounds(pack))

    heard = {key: sorted(row["sound"][4:] for row in identity["sounds"]) for key, identity in identities.items()}
    assert heard == {
        "demo:npc_rex": ["blip.rex", "rex.notice"],
        "demo:polygon": ["fist.hit", "rock.hit"],
        # Its own jab replaces the archetype's; the slam is borrowed.
        "demo:medic": ["blip.medic", "medic.jab", "rock.hit"],
        "demo:npc_car": ["car.horn", "car.rev"],
        "demo:npc_dog": ["dog.woof"],
    }
    # Synthesized at run time: no item, so the row names its registry.
    assert identities["demo:npc_dog"]["sounds"][0]["procedural"] == "game/demo/assets/audio/sfx_registry.ron"
    borrowed = next(row for row in identities["demo:medic"]["sounds"] if row["sound"] == "sfx:rock.hit")
    assert borrowed["places"][0]["borrowed"] == "polygon"
    assert items["sfx:rock.hit"]["characters"] == ["demo:medic", "demo:polygon"]
    assert "characters" not in items["sfx:ui.beep"]
