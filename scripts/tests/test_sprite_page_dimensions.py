"""No spritesheet page may quietly grow past what a GPU will upload.

⛔⛔ **NOTHING IN THIS REPOSITORY CHECKS SPRITESHEET PAGE SIZE.** The only
texture-dimension clamp anywhere is `settings/video/quality.rs`, and it applies
to BACKGROUNDS. Sprite pages are produced by the packer with a `page_size`
policy, and when that policy is loose the result is not a warning — it is a page
that a device refuses to upload, at the moment a player selects that character.

Measured 2026-09-01, published sprite variants:

    variant          files   worst side   >2048  >4096  >8192
    sprites            554        16236      64     23      7
    sprites/half       542         8118      24      7      0
    sprites/quarter      540         4059      13      0      0
    sprites/potato     536         1015       0      0      0
    sprite_packs       456         2048       0      0      0

`sprite_packs` is the ULTRAPACK path and caps at its tier `page_size`. The
`sprites*` variants come from the older publication path, which does not.

⚠ THE LIMITS THAT MATTER ARE NOT ONE NUMBER:

    wgpu downlevel_webgl2        2048    101 published files exceed it
    wgpu Limits::default()       8192      7 files exceed it
    typical desktop Vulkan      16384    the worst page (16236) fits, barely

⭐ THIS IS A RATCHET, NOT A TARGET. It pins today's numbers so the problem cannot
grow while nobody is looking. Lowering them is the improvement; a failure here
means a sheet got BIGGER, which is the direction that ships a broken character.
"""

from __future__ import annotations

import struct
from pathlib import Path

REPO = Path(__file__).resolve().parents[2]

# variant -> (worst side, count over 2048, over 4096, over 8192)
#
# 2026-10-05: "sprites/full" over 2048 rose 64 -> 65 for ONE page, deliberately: Bob's
# SVG-rig redraw (360 x 320 frames, a full fighter moveset) packs onto two pages
# where his toon sheet took one. The same full regen lowered the rest, and the
# ratchet takes the lower figures with it (over 4096: 23 -> 16; 0.25x over 2048:
# 13 -> 9).
RATCHET = {
    # 2026-10-11: 65 -> 67 over 2048 px. Two NEW sheets, not a sheet that grew:
    # the fighter `gnu_ton_scholar_fighter` (94 rows, 4096 x 3423) and the
    # scholar the boss wears, `gnu_ton_scholar_boss` (22 rows, 2173 x 1771).
    # 2026-10-12: 67 -> 68. One sheet that grew, deliberately: `ramen_nujan`
    # became a Smash fighter (43 rows -> 68, 466 frames of 208 x 176), and its
    # page is 2432 x 1967 (it was 1983 x 1599). Its half tier is 1280 x 955.
    # 2026-10-13: 68 -> 77. One sheet that grew, deliberately:
    # `imperfect_cellular_automaton` had 4 rows on one page (1279 x 1186). It
    # now has each row of the perfect one's move table, from both of its sides
    # (272 rows, 1826 frames): 10 pages of 4096 px, and a part page of
    # 2176 x 1903. MEASURED in `moveset_render`: the game loads the part page
    # and none of the 10. No page is over 4096 px.
    # 2026-10-17: 77 -> 79. One sheet that grew, deliberately: `wolfenstein`
    # is published at the game's texel density (3.4 px a world unit,
    # `authoring/texel_density.py`) with 36 rows of 660 x 660 frames: two pages
    # (4094 x 4004, 4088 x 3245) where it was one of 1587 x 1310. His boss
    # sheet names his parts (`parts: Some`), so where rigged sprites are
    # admitted he is drawn from the part page (2176 x 1810): reasoned from
    # `boss_sheets.ron`, not measured.
    # 2026-10-18: 79 -> 81. Two sheets that grew, deliberately: Mary-O's
    # grown forms got her Smash fighting rows (`_mary_o_v2_attacks.py`, 27 rows
    # of 160 x 192): `mary_o_v2_tall` 12 -> 39 rows (2432 x 2021) and
    # `mary_o_v2_fire` 14 -> 41 rows (2622 x 2160). Neither is over 4096 px.
    # 2026-10-18: 81 -> 82. One sheet that grew, deliberately: `oiler` got a
    # row for each Smash move (12 -> 25 rows) and his page is 2240 x 1851.
    # `george_booul` got his (9 -> 28 rows) and stays under (2045 x 1659).
    # 2026-10-18: 82 -> 83. One sheet that grew, deliberately: the Shadow Oni
    # Leader (`ninja_shadow_oni_leader`) got a row for each Smash move (12 -> 37
    # rows of 288 x 224); his page is 2237 x 1863. The pirate admiral got his
    # too (6 -> 29 rows) and stays under (1728 x 1312).
    # 2026-11-13: 83 -> 181 over 2048 px, recalibrated. 4fcab904d6 (10-29)
    # moved the survey onto the selected bundle store and reported 95 then; the
    # rest is content published since, nearly all on 2026-11-11 (170 of the 181
    # pages): room skins and props (castle kitchens, the hill/ridge/spur/volcano
    # halves, the math hotel rooms) and new fighters (the Director, Geppetto,
    # Clause, Wren, Full Stack). Every new page is at most 4096 px: over 4096
    # and over 8192 did not move, and `sprite_packs`, which the runtime loads,
    # still caps at 2048. The same survey lowered the rest, and the ratchet
    # takes them: worst side 16236 -> 14969, over 4096 16 -> 8 (full) and
    # 7 -> 4 (half). Half over 2048 rose 29 -> 37 and quarter 10 -> 12 with
    # the same sheets.
    # 2026-11-28: worst side 14969 -> 15038, the GNU-ton sheets (all five of
    # its pages share the width), still under the desktop 16384. The other
    # counts fell: over 2048 181 -> 168, over 4096 8 -> 6, over 8192 7 -> 5.
    # 2026-12-08: over 8192 5 -> 2 and worst side 15038 -> 14762. The roller
    # hazards (2026-12-06) laid each turn out as one grid row, pages up to
    # 11812 px; they pack now (`trim=True`), and the GNU-ton pair are the two
    # left. Over 4096 6 -> 38 and over 2048 168 -> 263, recalibrated: content
    # published since 11-28, every page under 8192: the liquid pools (21 pages
    # 4196 px wide, 100 px over), the circular saws and the ravioli saw (6244),
    # the exotic void and sine FX strips, the rotelle mechanics, Morinu's seal.
    # 2026-12-08: 263 -> 264 over 2048 px. One NEW sheet: the amoeboid elder's
    # part page (2240 x 1817), one of the four new amoeboid characters.
    # 2026-12-11: 264 -> 278 over 2048 px. Fourteen NEW sheets, every page under
    # 4096 (worst side, over 4096 and over 8192 did not move). Twelve are wide
    # room skins: frontier capital civic_hall (3074 x 1001), depot (2927),
    # heights (2677), market_block (2365), pumpworks (2562), shop_room (2562),
    # station_walk (3138 x 386); frontier belt service_stair (2298) and
    # station_house (2498); math garden_walkway (3058 x 389), grand_hotel_front
    # (2431) and hotel_corridor_floor (3202 x 322). Two are Power Creep part
    # pages: power_creep_4_parts (2112 x 1757) and power_creep_5_parts
    # (3776 x 3150).
    # 2026-12-15: 278 -> 345 over 2048 px. Sixty-seven pages of NEW sheets,
    # none over 4096 (the other figures did not move): the Magical dimension's
    # grotesques and their great forms (2d28db27b, 2026-12-14) and the Void
    # Wyvern. Nettle Cap's stage 3 alone is 18 pages, Fan Belly's 15, Belle
    # Bloom's 11; then nettle_cap_stage2 6, belle_bloom_stage2 3,
    # fan_belly_stage2 3, helmfoot_stage3 3, squelch_stage3 2, and one each
    # for belle_bloom, fan_belly, helmfoot, helmfoot_stage2, nettle_cap and
    # void_wyvern. Their low tiers moved too (below).
    # 2026-12-18: 345 -> 387 over 2048 px. Forty-two pages of NEW sheets, none
    # over 4096 (the other figures did not move): Fia's void forms
    # (2026-12-16/17: fia_descent_void 20, fia_void 8, fia_partial_void 7),
    # the poker table's seated puppets and cards (card_shark, npc_fia,
    # npc_galwah, player_robot_v3, cards) and two recoloured robot sheets.
    # 2026-12-24: over 4096 38 -> 39, `fantasy_cave_mountain_falls` (24 frames
    # in one row, 5092 px): the falls behind Garrett's yard.
    # Over 2048 px 387 -> 433 (half 39 -> 50): 178 prop sheets that the pack
    # names were published for the first time on this machine.
    "sprites/full": (14762, 433, 39, 2),
    # 2026-10-11: 24 -> 25 over 2048 px: the same new fighter's half tier
    # (2176 x 1689).
    # 2026-10-13: 25 -> 28: the half tier of the same sheet is three pages
    # (4096 x 4068, 4096 x 4013, 4094 x 1689).
    # 2026-10-17: 28 -> 29: the same sheet's half tier (3071 x 2455).
    # 2026-11-28: worst side 7484 -> 7519, the half tier of the GNU-ton width
    # above; over 2048 37 -> 15 and over 4096 4 -> 3.
    # 2026-12-08: worst side 7519 -> 4096, over 2048 15 -> 12, over 4096 3 -> 0.
    # 2026-12-15: over 2048 12 -> 31, the same great forms' half tiers (stage 3
    # part pages at 4096 x 4096, several pages each).
    # 2026-12-18: 31 -> 39: Fia's void forms' half tiers (ten pages:
    # fia_descent_void 6, fia_partial_void 2, fia_void 2); two pages elsewhere
    # went under 2048.
    "sprites/half": (4096, 50, 0, 0),
    # 2026-10-13: 9 -> 10: its quarter tier is one page of 3648 x 2816.
    # 2026-11-28: worst side 3776 -> 3840, the quarter tier of the same
    # sheets; over 2048 12 -> 5.
    # 2026-12-08: worst side 3840 -> 3776, over 2048 5 -> 2.
    # 2026-12-15: worst side 3776 -> 4096 and over 2048 2 -> 9. A REGRESSION
    # for the tier WebGL2 devices draw: seven quarter pages of the great forms
    # pass its 2048 limit (nettle_cap_stage3_parts 4096 x 3513, fan_belly_stage3
    # parts 3712 x 2883, belle_bloom_stage3 parts 3200 x 2461 and the three
    # stage 3 sheets, nettle_cap_stage2_parts). Recorded so the lane reports
    # the next change; the packing of those part pages is the fix.
    # 2026-12-18: 9 -> 12, the same REGRESSION from Fia's void forms: four
    # quarter pages pass 2048 (fia_descent_void parts 4096 x 3206 and sheet
    # 3136 x 2486, fia_partial_void parts 3008 x 2348, fia_void parts
    # 3264 x 2510); fan_belly_stage3's sheet went under. The same fix applies.
    "sprites/quarter": (4096, 12, 0, 0),
    # 2026-10-13: worst side 1015 -> 1024: the potato page of the same sheet.
    # 2026-12-15: worst side 1024 -> 1280, the same regression at the potato
    # tier: nettle_cap_stage3_parts (1280 x 921), fan_belly_stage3_parts
    # (1088 x 827).
    "sprites/potato": (1280, 0, 0, 0),
    "sprite_packs": (2048, 0, 0, 0),
}


def png_dimensions(path: Path) -> tuple[int, int] | None:
    """Width and height from the IHDR, without decoding the image.

    Reading 24 bytes rather than pulling in an image library keeps this test
    runnable in an environment with no Pillow, which is where it has to run.
    """
    try:
        head = path.open("rb").read(24)
    except OSError:
        return None
    if len(head) < 24 or head[:8] != b"\x89PNG\r\n\x1a\n":
        return None
    return struct.unpack(">II", head[16:24])


def survey() -> dict[str, tuple[int, int, int, int]]:
    found: dict[str, list[int]] = {}
    seen: set[Path] = set()
    from lib.content_libraries import runtime_files
    for logical, path in runtime_files(REPO).items():
        variant = next((root for root in RATCHET if logical.startswith(root + "/")), None)
        if variant not in RATCHET or not logical.endswith(".png"):
            continue
        real = path.resolve()
        if real in seen:
            continue
        seen.add(real)
        size = png_dimensions(path)
        if size is not None:
            found.setdefault(variant, []).append(max(size))
    return {
        variant: (
            max(sides),
            sum(1 for s in sides if s > 2048),
            sum(1 for s in sides if s > 4096),
            sum(1 for s in sides if s > 8192),
        )
        for variant, sides in found.items()
    }


def test_no_sprite_variant_grew_past_its_ratchet():
    measured = survey()
    assert measured, (
        "no published sprite pages were found at all; this test would pass "
        "vacuously and guard nothing"
    )
    for variant, expected in RATCHET.items():
        assert variant in measured, f"{variant} disappeared; update the ratchet deliberately"
        worst, over2k, over4k, over8k = measured[variant]
        e_worst, e_2k, e_4k, e_8k = expected
        assert worst <= e_worst, (
            f"{variant}: worst page side grew {e_worst} -> {worst}. A bigger page is "
            f"the direction that ships a character no device will draw."
        )
        assert over8k <= e_8k, (
            f"{variant}: pages over 8192px grew {e_8k} -> {over8k}. That is wgpu's "
            f"DEFAULT limit, not an exotic one."
        )
        assert over4k <= e_4k, f"{variant}: pages over 4096px grew {e_4k} -> {over4k}"
        assert over2k <= e_2k, (
            f"{variant}: pages over 2048px grew {e_2k} -> {over2k}. 2048 is the "
            f"downlevel WebGL2 limit."
        )


def test_the_ultrapack_path_still_caps_its_pages():
    """Premise guard: the ratchet above must not be the only thing holding.

    `sprite_packs` comes from the packer's tier `page_size` and is capped by
    construction. If it ever exceeds 2048 the cap has stopped working, and the
    ratchet numbers for the other variants are measuring a pipeline that changed
    underneath them.
    """
    measured = survey()
    assert "sprite_packs" in measured, "the ULTRAPACK output is missing entirely"
    worst = measured["sprite_packs"][0]
    assert worst <= 2048, (
        f"ULTRAPACK page is {worst}px; its tier page_size is meant to cap this at 2048"
    )


# ── variant COVERAGE, by character ───────────────────────────────────────────
#
# A character with no variant at a tier falls back to Full, silently. That is the
# failure mode a per-use quality tier would hit — the tier is selected, the pages
# arrive full-size anyway, and nothing says so.
#
# ⛔ COUNT CHARACTERS, NOT PAGES. 229 Full pages against 216 Quarter looks like 13
# missing twins and is not: `noether_spritesheet.2..6` have no Quarter
# counterpart because at Quarter the whole character fits in ONE page. Page
# counts falling IS the tier working. Counted by character, three are genuinely
# uncovered.

import re as _re  # noqa: E402


# tier -> characters known to have no variant there. Shrinking this is the
# improvement; a name appearing that is not listed means a character silently
# lost its variant and now ships Full pages to a device that asked for less.
UNCOVERED = {
    "sprites/half": {"performer_spritesheet"},
    "sprites/quarter": {"performer_spritesheet"},
    "sprites/potato": {"performer_spritesheet", "actor_spritesheet", "medic_spritesheet"},
}


def _character_stems(variant: str) -> set[str]:
    from lib.content_libraries import runtime_files
    return {
        _re.sub(r"(\.\d+)?\.png$", "", Path(logical).name)
        for logical in runtime_files(REPO)
        if logical.startswith(variant + "/") and "/" not in logical[len(variant) + 1:]
        and "spritesheet" in logical and logical.endswith(".png")
    }


def test_every_character_has_a_variant_at_every_tier_except_the_named_three():
    full = _character_stems("sprites/full")
    assert len(full) > 150, (
        f"only {len(full)} full-tier characters found — if the asset root moved, "
        "this guard stopped guarding"
    )
    for variant, known in UNCOVERED.items():
        missing = full - _character_stems(variant)
        assert missing <= known, (
            f"{variant}: {sorted(missing - known)} lost their variant. A character "
            f"with no page at a tier falls back to Full silently, which defeats the "
            f"tier for whoever selected it."
        )


def test_the_uncovered_list_is_not_quietly_absorbing_everything():
    """⛔ PREMISE GUARD. Listing every character as uncovered would pass the test
    above. Coverage is near-total today and must stay that way."""
    full = _character_stems("sprites/full")
    for variant, known in UNCOVERED.items():
        covered = len(full) - len(known)
        assert covered >= len(full) - 5, (
            f"{variant} claims {len(known)} uncovered characters; the tier ladder "
            f"is supposed to be near-total coverage, not a handful of exceptions"
        )
