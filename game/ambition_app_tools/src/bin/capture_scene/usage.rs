//! The tool's help text (`--help`), kept apart from the code that reads the
//! options it describes.

pub(crate) const USAGE: &str = "\
capture_scene — photograph a room or a shell route through the real render stack.

USAGE:
    capture_scene <ROOM_ID> <X,Y|player> [OUT.png] [WIDTHxHEIGHT] [OPTIONS]
    capture_scene --route <ROUTE_ID> [OUT.png] [WIDTHxHEIGHT] [OPTIONS]

OPTIONS:
    --art-snapshot      write OUT.art.json with live identities and sprite selection
    --rewind-distance N check a local sync test over N frames before each shot
                        requires a room and --at-tick (0 draws the baseline)
    --library PATH     select a content library manifest before the game loads its defaults
    --project PATH      run a project (project.ron or its directory): its modules and pack
    --warmup N          frames to settle before the first shot [default: 60]
    --frames N          take N shots, numbered <stem>.NNNN.png [default: 1]
    --stride K          sim frames between shots of a sequence [default: 1]
    --character ID      spawn the player AS this catalog character
                        (with --route smash_gameplay: seats a match of two)
    --stage LABEL       with --route smash_gameplay: the stage, as its button
                        on the select screen names it
    --skin LOOK         with --route smash_gameplay: the second seat wears
                        LOOK, a Smash skin of the --character
    --route ID          photograph a shell route instead of a room
    --press SEQ         drive input first, e.g. `Down,Enter` or `touch:167x523`
                        (`hold:up` / `release:up` / `wait:30` also work).
                        `touch:AxB>CxD` drags a finger from A,B to C,D.
                        A mouse and keys for the developer panels, as in
                        `key:f11,until:Saved,click:Platforms`: `click:P`,
                        `point:P`, `pull:P>P` (left drag), `pan:P>P` (right
                        drag), `wheel:N`, `key:ctrl+s`, `down:shift`, `up:shift`, `type:TEXT` and
                        `until:TEXT`. P is a pixel `640x360`, a place in the
                        room `@1200x900`, or a text that a panel shows. Focus
                        `player` lets the editor move the camera. The text of
                        the panels goes to OUT.panel.txt.
                        Keys reach menus and lobbies, not gameplay.
                        A sequence that ends the session (a quit to the
                        title) leaves no player: name the focus as X,Y.
    --player-beside ID[@TICK]
                        stand the player at the edge of the first body
                        wearing catalog character ID on sim tick TICK
                        [default: 60]
    --interact-on-arrival
                        press Interact on the tick --player-beside arrives
    --interact-at TICK  press Interact on sim tick TICK (a door or a switch
                        the player stands at, --player-at). Repeat for more.
    --open-menu PAGE[@TICK]
                        open the player's menu on PAGE (items, map, quest or
                        system) at sim tick TICK [default: 60], as Start does
                        in play; `--press Left` / `Right` then turns the cube
    --body-warp out|in[@SECONDS]
                        take every part-drawn body apart by the teleport warp
                        of a blink, one time each SECONDS [default: 1.0], on
                        the row it draws
    --wear ID=LOOK[@TICK]
                        the first body wearing catalog character ID wears
                        LOOK from sim tick TICK [default: 60], as a
                        conversation's `<<transform>>` asks; repeat for more.
                        A look with a `transform` row plays it.
    --milestone ID      boot with the save of the story milestone ID (its facts,
                        and where its people are); the room is the one named
    --save-flag NAME    boot with the world flag NAME set in the save; repeat
                        for more. A placement with a `present_when` (the won
                        car of a game show) is answered from it.
    --flag NAME[@TICK]  record the world flag NAME on sim tick TICK
                        [default: 1]; repeat for more flags. A room that reads
                        its state from a flag is photographed in that state.
    --hour [DAY:]H[@TICK]
                        set the clock to hour H (0 to 24) on DAY [default: 1]
                        at sim tick TICK [default: 2].
    --weather NAME      show the weather clear, drizzle, rain, storm, after or dust
                        in the rooms that are under the sky.
    --switch NAME[@TICK]
                        turn the switch NAME on at sim tick TICK [default: 1],
                        as a press would; repeat for more. Films what a switch
                        commands, such as a gate portal booting.
    --dial-gate ZONE:ADDRESS[@TICK]
                        dial a gate through the network at TICK [default: 1].
    --boss-blow TICK[xHEARTS|xall]
                        take HEARTS [default: 1] of each boss's health on sim
                        tick TICK, and flash it, as a blow that lands does;
                        repeat for more blows. A blow leaves a boss 1 heart;
                        `xall` is the killing blow, which films its death. A boss that
                        refuses damage (asleep, in its intro) takes none. What a boss does when it is hurt is
                        photographed with no player that swings.
    --over-the-top TICK
                        with --route smash_gameplay: throw the first fighter
                        off the top of the stage from sim tick TICK
    --player-flash TICK
                        hold the player lit by the damage flash from sim tick
                        TICK on, as a blow that lands lights it
    --card-view         draw the orthographic 3D card view (RV2) beside the
                        2D view, in the lower right of the same window
    --renderer KIND     perspective (default), orthographic, plane, oblique, or inset
    --renderer-at KIND@TICK
                        change the gameplay renderer at a sim tick. Repeat for more.
    --quality-at PROFILE@TICK
                        change the visual quality at a sim tick. Use @0 to set
                        the initial quality. Repeat for more. This option
                        requires AMBITION_QUALITY_PROFILE to be unset.
    --perspective-distance UNITS   set the reference camera distance in perspective
    --perspective-fov DEGREES      set the vertical field of view in perspective
    --scenery-depth SCALE          scale the distance between backdrop planes
    --card-orbit Y,P    orbit every card view by YAW,PITCH degrees, as a
                        middle drag would (limited the same way)
    --at-tick TICK      take the first shot at this simulation tick. Take
                        later shots by --stride ticks. Enables --tick-per-frame.
    --measure-from TICK record wall time per frame up to the single --at-tick
                        shot. Writes <stem>.frame-ms.json before readback.
    --player-at X,Y[@TICK][:VX,VY[:launch]]
                        put the player at world X,Y (its centre) on sim tick
                        TICK [default: 60], at rest or moving at VX,VY px/s.
                        Append :launch to apply the native launch reaction,
                        which can tumble a fighter. Repeat for more places.
                        In a match, this moves the first seat.
    --split X,Y[@TICK]  a second player joins with a pad on sim tick TICK
                        [default: 30], the screen is always split, and the
                        second player is put at world X,Y 20 ticks later
    --grapple X,Y[@TICK]
                        hang the player on the grapple's rope from world X,Y
                        on sim tick TICK [default: 1], as a bite there does,
                        from where and how fast it is; with --player-at and
                        --frames, films a swing
    --player-dies TICK  the player dies on sim tick TICK (the ordinary death
                        report), to film its death; repeat for more deaths
    --purse N           hold the player's wallet at N coins until the first
                        --player-dies tick, so a death has coins for its fee
                        to take and the film shows what it took
    --player-climbs     a --player-at placement also puts the body in the
                        climbing mode, to photograph it on a ladder; give a
                        point in a climbable region
    --player-holds NAMES[@TICK]
                        the player holds the controls NAMES from sim tick TICK
                        [default: 60]: up, down, left, right, walk, jump,
                        attack, grab, special, shield, blink, dash, confirm, projectile
                        (the fire button, held to charge), joined with `+`,
                        or `none`.
                        Use aim_left, aim_right, aim_up or aim_down with
                        attack to set the direction of the attack press.
                        A button the hold before did not have down is pressed
                        on TICK and held after it. Repeat for a sequence; the
                        last hold that started applies
    --input-stream PATH replay the primary seat's 60 Hz recording at its ticks
    --command 'COMMAND LINE@TICK'
        run one authored command in the room at a tick, as its script would
        (repeatable): --command 'fire.set pond_cottage_hearth 2 1.5@200'
    --ignition TARGET:LOOK:INTENSITY[@TICK]
                        preview fire on a body ID, prop kind, or player
    --fracture TICK:LOOK:X,Y,W,H:SEED[:STYLE]
                        preview a break from the given center and size.
                        STYLE can be auto, cuts, authored, or particles.
                        Use a room that loads LOOK, or use - for neutral pieces.
                        Set AMBITION_QUALITY_PROFILE to choose the preview quality.
    --rigid-fracture    allow Avian motion for eligible pieces (physics_debris build)
    --dump-targets-at TICK
                        save private RGBA camera targets beside the output
    --portal-at TICK:INDEX:X,Y:NX,NY:HALF_LENGTH
                        stage a fixed aperture; even/odd indices form pairs
    --portal-shot TICK:X,Y:DX,DY[:b]
                        fire a portal shot on sim tick TICK from world X,Y
                        along DX,DY: end A of the capture's own pair, or end
                        B; repeat for more shots. A second shot of one end
                        replaces the first portal of that end. The pair is
                        not a gun's: a gun's portals go when no gun is in the
                        room.
    --shot TICK:X,Y:DX,DY:LOOK
                        fire a projectile on sim tick TICK from world X,Y
                        along DX,DY, to photograph its look; repeat for more.
                        LOOK is a projectile look id: fireball, hadouken and
                        hadouken_super are the named kinds (their own body
                        and flight); any other id flies straight on the body
                        of a plain ranged shot; `-` is a shot that names no
                        look. The player owns the shot.
    --tick-per-frame    advance exactly one sim tick each frame, and hold the
                        clock while a shot is read back: shots are --stride
                        ticks apart and a film is the same each run (each
                        shot logs its sim tick)
    --seam PORTAL:window|far
                        one side of a portal window seam check
                        (`scripts/checks/check_portal_window_seams.py`). Both sides
                        hide the parallax layer in front of the play, which
                        is not seen through a portal. `window` writes
                        <OUT>.seam.json beside the shot: the window of PORTAL
                        in pixels, and the map from each pixel of it to the
                        pixel of the `far` shot that shows the same place.
                        `far` turns the windows off and puts the camera where
                        the view through PORTAL is. PORTAL is a channel (as
                        `c131`) or a world X,Y (the portal nearest to it).
    --portal-capture-bytes N
                        limit capture-target storage; zero uses clipped material proxies
    --portal-convention rotation|reflection
    --portal-budget HOPS,PIECES,SCALE_EXPONENT
                        select the physical mapping before the simulation starts
    --portal-effect off|cones
                        draw portals with body pieces only (`off`), no view
                        windows, or with the windows (`cones`, the default)
    --carry on|off      the portal pairs carry what goes through them (on, the
                        default), or draw each drawable whole on its side (off,
                        to compare a film against)
    --gear ID[@TICK]    the player wears a catalog equipment row (including
                        its ability grants) or a `worn_gear` id, such as
                        `space_helmet`, from TICK [default: 1]; repeat for more
    --limbs-unseen all|SLOT[,SLOT]
                        draw no limb (or these limbs, as `hand_right`) of a
                        part-drawn body: its `limb:<slot>` tracks, in the body
                        and in the limb's twin. With --tick-per-frame, a film
                        with the limbs and one without differ by the limbs'
                        pixels alone
    --item TICK:X,Y:VX,VY:ID
                        throw held item ID into the world on sim tick TICK at
                        world X,Y with velocity VX,VY (px/s), as a hand
                        releases one; repeat for more. `seam_gauge` is the
                        plate the seam lab measures portals with.
    --guard X,Y:INTEGRITY[:parry|:hit|:blow@PHASE]
                        draw a bubble shield at world X,Y, INTEGRITY whole
                        (1 to 0); `parry` draws it in a parry, `hit` gives it
                        a blow two times each second, `blow@PHASE` holds one
                        moment of the beat of a blow (0 to 1); repeat for
                        more. No body holds it: it is to photograph the look.
    --press-during N    open the shutter N press-driving frames in, INSTEAD of
                        after the sequence finishes — the only way to photograph
                        a frame that exists only WHILE an input is being
                        delivered (a menu's opening frame, a key's held pose).
                        `--press Enter --press-during 1` shoots with Enter still
                        down; a tap's press and release are two frames. With
                        `--frames N` the stride is counted in press frames too.
                        ⛔ Fails (exit 2) rather than falling back to the
                        ordinary capture if the sequence runs out first.
    --include-ui        keep the game's UI in the shot
    --dev-overlays      stop silencing the developer chrome
    --nav-overlay       draw the surface graph a navigating body is advised from
                        (surfaces green, hops yellow, drops orange)
    --geometry-overlay A,B,prefix.  draw the same observations as inspect_geometry (all for every provider)
    --geometry-subject view|room|SIM_ID  select the geometry query context
    --combat-overlay    force the COMBAT gizmos on (hitboxes, collision boxes)
    --device xbox|playstation|switch|generic
                        the primary seat holds a pad of that family, so signs and
                        prompts name and draw its buttons (default: the keyboard)
    --player-glow       the body the player drives wears the highlight glow
                        (`ActorGlow::player_highlight`), whatever the game says
    --look-depth FOG,PATCHES
                        the fog in front of the sky of the two-state room look
                        (`RoomLookDepth`): how much, from 0 to 1, and how much
                        it is in patches, from 0 to 1. The default is 0.22,0.5.
    --portal-windows seamless|tinted-blue|tinted-gold
                        the look of the portal windows (the player's
                        `Video > Portal Windows`); seamless by default,
                        whatever the user's settings say
    --camera-zoom NAME  how much of the world the camera shows: duel (the
                        default, 568 by 320 units), tight, combat, arena,
                        cinematic or debug (1600 by 900)
                        The blur of the sky is in its art (`room_look_sky.py`).
    --camera-roll DEG   rotate a fixed X,Y view; excludes player, route and fit-room views
    --boss-hp F         hold every boss's health at fraction F of its max, to
                        photograph art it wears by its wounds
    --screen-effect E   force screen post-process effects on, comma separated:
                        crt, grain, vignette, robot, underwater, deep_dream.
                        The `low` tier draws them at half strength; name
                        `high` or `ultra` for the full effect. The tool says
                        so when a tier scales them to nothing.

QUALITY:
    Set AMBITION_CAPTURE_AUDIO_DEVICE=1 to route capture audio to the device.
    The default visual quality profile is `medium`. Set
    `AMBITION_QUALITY_PROFILE` to use another profile. Use `potato` only for
    performance measurements. It removes the backdrop and screen shaders.
    --fit-room          frame the whole room instead of a point
    -h, --help          print this and exit

NOTES:
    `--dev-overlays` does NOT turn the gizmo pass on — it only stops this tool
    silencing the HUD. For boxes in the shot you want `--combat-overlay`.

    --frames is what makes an animation: a single shot keeps the exact output
    path you named, a sequence numbers its files.
";
