"""Each simulation reader of a replayed message channel keeps a replay cursor.

A hosted room replay gives each channel that a rewind clears a private stream
(`docs/systems/room-replay.md`). A plain `MessageReader` has one cursor for
both streams. In the replay it reads nothing, because its cursor is ahead of
the new stream; after the replay it reads old live messages again. The static
review of 2026-12-24 found seven such readers (S3): loot, summons, wave mobs.

The scan reads the source text. A reader that runs only outside the simulation
(presentation, a tool) is stated below with its reason.
"""

from __future__ import annotations

import re
import subprocess
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]

CHANNEL = re.compile(r"(?:clear_message_on_rollback|register_room_replay_message)::<\s*([\w:]+)")
READER = re.compile(r"(?<![A-Za-z])(?:MessageReader|MessageCursor)<\s*(?:'\w+,\s*'\w+,\s*)?([\w:]+)")
INLINE_TESTS = re.compile(r"#\[cfg\(test\)\]\n(?:pub(?:\(crate\))? )?mod \w+ \{")

#: Paths whose readers draw, sound or measure. They run after the ticks of a
#: frame, on the live stream, which the replay puts back.
OUTSIDE_THE_SIMULATION = (
    "crates/ambition_render/",
    "crates/ambition_camera_presentation/",
    "crates/ambition_audio/",
    "crates/ambition_replay_messages/",
    "game/ambition_app_tools/",
    "game/ambition_demo_smash_app/src/tools/",
    "game/ambition_content/src/presentation/",
)

STATED = {
    ("crates/ambition_hosted_world/src/room_rollback.rs", "CheckpointCommitted"): "the host's own cursor, read on live ticks only",
    ("crates/ambition_platformer2d_host/src/portal.rs", "PortalBodyTransited"): "the view's pose warp and camera, in the frame schedule",
    ("game/ambition_content/src/bosses/specials/mod.rs", "ActorActionMessage"): "a helper of the tests (`#[cfg(test)]`)",
}


def sources() -> dict[str, str]:
    names = subprocess.check_output(["git", "ls-files", "crates", "game"], cwd=REPO, text=True).split()
    return {name: (REPO / name).read_text() for name in names if name.endswith(".rs") and (REPO / name).exists()}


def channels(texts: dict[str, str]) -> set[str]:
    return {match.group(1).split("::")[-1] for text in texts.values() for match in CHANNEL.finditer(text)}


def plain_readers(name: str, text: str, replayed: set[str]) -> list[tuple[str, str, int]]:
    if "/tests" in name or name.endswith("tests.rs"):
        return []
    inline = INLINE_TESTS.search(text)
    end = inline.start() if inline else len(text)
    return [
        (name, match.group(1).split("::")[-1], text[: match.start()].count("\n") + 1)
        for match in READER.finditer(text, 0, end)
        if match.group(1).split("::")[-1] in replayed
    ]


def test_each_simulation_reader_of_a_replayed_channel_has_a_replay_cursor():
    texts = sources()
    replayed = channels(texts)
    assert len(replayed) > 80, "the scan no longer finds the channel registrations"
    found = [row for name, text in texts.items() for row in plain_readers(name, text, replayed)]
    wrong = [
        f"{name}:{line} reads {channel}"
        for name, channel, line in found
        if not name.startswith(OUTSIDE_THE_SIMULATION) and (name, channel) not in STATED
    ]
    assert not wrong, "use `ReplayMessageReader` (docs/systems/room-replay.md):\n" + "\n".join(wrong)
    stale = set(STATED) - {(name, channel) for name, channel, _ in found}
    assert not stale, f"these stated readers are gone, remove them: {stale}"


def test_the_scan_sees_each_spelling():
    text = "fn a(mut m: bevy::prelude::MessageReader<x::Hit>) {}\nstruct B<'w, 's> { m: MessageReader<'w, 's, Hit> }\nfn c(m: ReplayMessageReader<Hit>) {}"
    assert [line for *_, line in plain_readers("crates/a/src/lib.rs", text, {"Hit"})] == [1, 2]
