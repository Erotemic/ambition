# The History dimension

**State:** a Development place, and the release does not include it. It has 84 rooms. No work on it
is selected. Keep its people and parts usable in other dimensions.

Jon (2026-11-03): "Add a history dimension. This will be a great use for
Genghis Can and Genghis Cant. We will need to add other historical figures.
I want to go world history angle with this. So this is a big dimension.
Think Crash Course World History: the game. We don't need to get it all in
the first pass, but this is the idea I'm going for."

Jon (2026-11-03, the second pass): "History is nonlinear, so I want different
floors / heights to be different contemporaneous eras. We need to start in
Africa with nomadic history and branch to effectively every major land mass,
and that's before we get to the crescent. I think we can do quite a lot with
a 2d grid layout here."

## What it is

A grid. East is later: each column is an age. Each floor is a region of the
world, so the rooms of one column are contemporaneous. A way up and down
joins two floors of one column only where the two regions were in contact
at that time: a hole with a one-way hatch in the upper room's floor, over a
tower of ledges in the lower room (no ladders: Jon, 2026-11-04, "Ladders
should be used very sparingly in the game. Platforms and 'leveled' level
designs are what we want"). A cell is 2800 by 640: a level to cross, not a
shaft to climb. Each room has a development blurb under its title, where
and when and one checked fact (`blurbs.py`), and dates are BCE and CE. The gate (DYNASTIC, `data/gate_network.ron`) is in the Cradle, the
Great Rift Valley 300,000 years ago, at the bottom left. Everyone starts in
Africa. The way out is the great dispersal: up column 1, from
the southern coast through the Levant to Europe, South Asia, Sahul, the
mammoth steppe and Beringia. Only after that do the rooms of farming begin.

Each room is an outdoor room with its own biome, two or three kinds of
creature and its people; some have a building by a door. The east end of
Europe is the Industrial Age, with a sign "TO BE CONTINUED".

It is a world-history dimension, not a European one. Farming is invented
five times in the grid (the Crescent, the Yellow River, the New Guinea
highlands, the first maize, and the Green Sahara's cattle), and each time by
the people who were there.

The host is Clio, the Muse of History (an original character). She keeps
the record and sighs about the footnotes.

| | |
| --- | --- |
| Gate | `DYNASTIC`, ring `history_cradle_gate` in `history_cradle`, terminal `history_gate_terminal` |
| World | `history.ldtk` (`data/worlds.ron`: `world.history_ldtk`) |
| Generator | `game/ambition_map_assets/ambition_content/generators/history/make_specs.py` (the map submodule; it writes its area specs to the temp folder) |
| Dialogue | `dialogue/sandbox/history.yarn`, one node per resident, named after its spec |
| Test | `game/ambition_app/tests/the_history_dimension.rs` |
| Art | the sprite tools: `backgrounds/history_eras.py` and `backgrounds/history_origins.py` (the biomes), `targets/characters/` (the creatures), `data/townsfolk/history_*.chargen.yaml` (the residents; Lucy, who is not a modern human, is her own drawing, `targets/characters/history_lucy.py`), `targets/props/history_*_props.py` |

## Tone

- Parody and puns, never mockery of a people or a faith. The jokes are on
  the famous (kings, generals, explorers, economists) and on how history is
  told: who wrote it, who carved it bigger, who chiselled whose name off.
- Each resident knows their own era well and is often wrong about the
  others. Many lines end on the real lesson of the topic (farming made people
  shorter; the first writing is a receipt; the Silk Road was many roads).
- Prehistory has no famous names. Its people are original (the first
  painters, farmers and navigators) and are told with respect, with a few
  scientists who dug them up as parodies. The Aboriginal and Native American
  rooms show skill and age, with no sacred designs.
- Serious things are not jokes. The Middle Passage has a plain sign in the
  harbour. Columbust says out loud that what happened to the people already
  in the Americas is not funny. The Luddites are told fairly.
- No religious founder is a character.

## The grid

             C0       C1            C2              C3           C4          C5          C6     C7          C8
    R0 Americas       beringia      maize           olmecs       maya        taino       haiti
    R½ S. America                   andes           caral        amazonia    palmares    rio 1888
    R1 East Asia      mammoth st.┐  yellow river    shang        silk road   song        steppe kamakura
    R1½ E. coasts     mammoth st.┘  jomon           taiwan       silla       joseon      heian  edo         meiji
    R1¾ Micronesia                                  marianas     nan madol   marshalls   yap    nauru       bikini
    R2 Oceania        sahul         highlands       lapita       wayfinders  rapa nui    tonga  aotearoa    waitangi
    R2¼ Australia     lake mungo    budj bim                                                                sydney cove
    R2½ SE Asia       sulawesi      austronesians   dong son     srivijaya   angkor
    R3 South Asia     south. route  mehrgarh        indus                                muslin company     ekushey
    R4 Europe         ice age       first farmers   megaliths    celts       vikings     sail   industrial
    R5 Med./SW Asia   levant        crescent        uruk         classical
    R6 Africa cradle  south. coast  green sahara    nile         aksum       timbuktu    benin  the fort
    R6½ C. Africa     ishango                                                            kongo  ndongo      free state

The columns: C0 origins (300,000 years ago), C1 the great dispersal (70,000
to 12,000 years ago), C2 the first farmers (10,000 to 3,000 BCE), C3 the
first cities and the Bronze Age, C4 the classical age, C5 the middle ages,
C6 the age of sail, C7 the industrial age.

The ways up and down (each is a hole with a one-way hatch in the upper room's
floor, over a tower of ledges in the lower room):

| column | floors | why |
| --- | --- | --- |
| C1 | Africa and the Levant, the Levant and Europe, Europe and South Asia, South Asia and Sulawesi, Sulawesi and Sahul, Sahul and the mammoth steppe, the mammoth steppe and Beringia | the great dispersal: one road out of Africa to every land mass; every island of Wallacea was reached by sea |
| C2 | the Austronesian islands and the New Guinea highlands | the newcomers from Taiwan meet the first farmers of New Guinea |
| C2 | the Green Sahara and the Crescent, the Crescent and Europe | cattle and wheat go both ways; farming walks into Europe |
| C3 | Taiwan and the Marianas, the Marianas and the Lapita voyagers | the Austronesians sail from Taiwan into the Pacific; the Chamorro reached the Marianas about 1500 BCE, as the Lapita set out (this way was the atlas's road from the Shang court until Taiwan was built, and went straight from Taiwan to the Lapita until the Marianas were) |
| C4 | the Silk Road and Silla | glass from Rome and Persia in Silla's tombs |
| C5 | Song China and Joseon | printing: Song's movable type, then Korea's metal type |
| C6 | Dhaka and the Age of Sail | the Company's ships carried the muslin to Europe |
| C7 | the Company and the Industrial Age | Lancashire's machine cloth undercut Bengal's weavers |
| C6 | Haiti and Rio, 1888 | haitianismo: Brazil's slaveholders feared another Haiti until the end |
| C3 | the Nile and Uruk, Uruk and the megalith builders | Egypt and Sumer trade; tin comes south from the north |
| C4 | Aksum and Rome, Rome and the Celts | the Red Sea trade; the frontier |

The generator has the room table: each room's biome, people, creatures and way through.

Seven rooms and the temple of Borobudur are buildings by a door: the painted cave, the temple
granary, the pyramid tomb, the colosseum, the great ger, the library of Timbuktu and the cotton mill.

### The two roads through the Great Wall

Genghis Can and Genghis Can't (catalog `npc_genghis_can`, `npc_genghis_cant`,
built before this dimension) stand at the west face of the Wall.

- Ask Genghis Can, and he says yes before you finish: the gate in the Wall
  opens (`history_can_says_yes`). It is the short road, and the garrison
  (horse archers and wolves) waits at its foot.
- Ask Genghis Can't, and he has found another way: a bamboo scaffold up the
  west face (`history_cant_says_maybe`; three planks that are LockWalls gated
  by `not world.flag_set`), along the rampart and down over the garrison's
  heads. "We arrive at the same place, later."

Each flag opens its own road and not the other's
(`each_brother_at_the_great_wall_opens_his_own_road`).

## Music

Jon, 2026-11-03: "I also think we will want new music for different
locations in the history dimension." Each floor (region) has its own cue, so
the music stays with the player who walks east through the ages
(`MUSIC` in the generator, `generators/history/make_specs.py`). Each cue is a
composer script, `tools/ambition_music_renderer/dev/compose_<cue>.py`, which
writes `scores/active/<cue>.music.yaml`. All melodies are original. The
instruments are real samples, most of them from the Versilian VCSL library.

| floor | cue | title | colour |
| --- | --- | --- | --- |
| Africa | `history_africa_first_footsteps` | First Footsteps | G Mixolydian, 12 pulses felt as 4×3 and 3×4; mbira dzaVadzimu and nyunga nyunga interlock, balafon and kalimba call and answer, wordless choir |
| Mediterranean / SW Asia | `history_crescent_between_the_rivers` | Between the Rivers | Arabic disco-funk, D major at 118 (eight bars of D minor and the Hijaz on A); darbuka on the maqsum, kit and claps, funk bass, harp as the Lyre of Ur, unison strings, saxello chorus |
| Europe | `history_europe_solstice_stones` | Solstice Stones | a fireside jig, D major in 6/8 at 168; tin whistle and fiddle trade the tunes over guitar, bodhran, light kit and walking bass; a gentler harp-and-fiddle middle |
| South Asia | `history_south_asia_monsoon_road` | The Monsoon Road | bhangra-disco, D Mixolydian at 104, swung; dhol over four-on-the-floor, disco-octave bass, a tumbi riff on plucked psaltery, a bending synth lead, violins on the chorus |
| East Asia | `history_east_asia_yellow_earth` | Yellow Earth, Long Sky | steppe rock at a gallop, B major pentatonic at 144; galloping guitars, bass and kick, a solo cello in the horsehead fiddle's register, the Dan Tranh doubling the riffs |
| East Asia's courts (Song, Joseon, Heian) | `history_east_asia_ink_and_silk` | Ink and Silk | G major pentatonic, 66 BPM; đàn tranh as the guzheng, gayageum and koto, bending into its notes; recorder as the bamboo flute; a bell at each phrase, a woodblock clapper at the seams, as the bak opens Korean court music | <!-- cite-ok: a music cue, not a test -->
| Southeast Asia | `history_southeast_asia_bronze_and_rain` | Bronze and Rain | sixties Phnom Penh surf-garage rock, E minor at 152; tremolo lead, offbeat clean guitar, combo organ; a gamelan bridge (gong, vibraphone core, two interlocking glockenspiels) | <!-- cite-ok: a music cue, not a test -->
| Oceania | `history_oceania_sahul` | Sahul | a rock band with a didgeridoo in it, C# minor at 112; ringing riff, acoustic strum, floor toms, clapsticks, the didgeridoo's C# drone and a breakdown where it speaks |
| Americas | `history_americas_land_bridge` | Over the Land Bridge | chicha (Andean cumbia), A minor at 100; twangy guitars in thirds, organ offbeats, guiro, rolling bass, the clay ocarina with the C major tune |

The buildings take the cue of their region (the Granary, the Great Ger,
the Timbuktu Library), except where the place has its own mood.
The rooms of the end of slavery in the Americas (the Haitian Revolution,
Palmares, Rio on 13 May 1888) play `history_liberty_batucada`, "Liberty
Batucada": a samba batucada with a rara band's hocketing horns, Bb major at
104 (2026-11-29).

### Rules for new cues

Jon, 2026-11-04: "not all songs have to be Smaltzy, or rather if you write
new music avoid things that are Smaltzy. Do more pop, more genres. But keep
it video game friendly and loopable. The industrial zone should not reuse
wolfenstein's fight song. Songs played in castle godwin belong there, so
need new replacements. But less blaze (although I get it the other songs
are being respectful, we can be a bit less respectful as we move forward in
time and towards the dominant power of the time)."

1. **No schmaltz.** A new cue has a groove and a hook, not a slow wash of
   pads. Use pop and many genres (ska, funk, electro-swing, synth-pop,
   rock, trip-hop, drum and bass, chiptune), with the region's instruments
   where they fit.
2. **Game music first.** It loops without a seam (`dev/measure_loop_join.py`),
   its sections can stand alone, and its tune does not tire after ten loops.
3. **A History room plays History's own cues.** It does not borrow a cue
   that belongs to another place. In the generator's `MUSIC`, every value is
   a `history_*` cue.
4. **The tone follows the power.** The early rooms, the colonised and the
   sober rooms keep their respect. As the map goes forward in time and
   toward the dominant power of each age (Rome, the Age of Sail, the
   Industrial Age, the Company), the music can be cheekier and less
   reverent.

The generator asserts rule 3: a `MUSIC` value that is not a `history_*`
cue stops it.

Edo and Meiji have `history_japan_floating_world`. Kongo and Ndongo have
`history_central_africa_sebene`. Tonga and Samoa, Aotearoa and Waitangi have
`history_pacific_island_reggae`.

Read `reports/quality_brief.txt` of a cue for "fallback" before you publish it: a silent
instrument can get a General MIDI one in its place. Measure the tuning of a sample before you
use it (`cue tuning-audit <cue>`).

## The road ahead

Jon, 2026-11-03: "Let's make this dimension stupidly comprehensive. Let's
make sure we prioritize representation and impact. We don't have to have
this be a perfect grid either, in fact, we should bias away from that."

Jon, 2026-11-04: "Polish the history dimension, make it much more
interesting, fun, expansive, immersive, accurate, authentic, aesthetic. Are
we giving proper representation to the different populations? ... Imagine
different players around the world playing and then asking themselves:
where's my history? Do we have an answer? Let's make sure there is an answer
and it is a good one. ... build something open and sprawling. That will
require a very good plan so we aren't going into it blind." And: "not every
room needs to be big and open, we can have corridors."

### The atlas: the reference for what is missing

The History atlas is a graph of world history in the worldbuilding lab. It is a plan and not canon.
Its data is `data/history_atlas/` there, and its tool is `history_atlas.py`:

- `check` and the tests: each country and each listed people has at least a planned place, each
  topic is planned, the built part is the game, and no parody touches a sober topic.
- `report --out <file>` writes the coverage tables. `where "Puerto Rico"` answers one player.

Jon, 2026-11-04: "Imagine different players around the world playing and then asking themselves:
where's my history? Do we have an answer?"

A link of the atlas is a succession, a contact, a diffusion, a comparison, or an atlas shortcut. A
shortcut is a way of the game that is not history. It must say so in its room.

### The shape of the map

The grid is the spine, and Jon wants it to be less of a grid. Jon, 2026-11-04: "not every room
needs to be big and open, we can have corridors." The other shapes are a corridor (a journey, low
and quick), a hub (a town with several ways out), a tall room (levels joined by terrain) and a
pocket (a small room by a door). A memorial is a pocket, so that the player chooses to go in. It is
never on the only road. Use ships, gates and one-way doors for a contact that is far away.

### How a room earns its place (in order)

1. Representation: a people or a region the dimension does not show yet,
   or shows only through someone else's eyes (the atlas's "Where's my
   history?").
2. Impact: what still shapes the world now. Zero and algebra, paper and
   printing, the plough and the potato, the Atlantic slave trade and its
   abolition, empires and their ends, revolutions, the world wars.
3. Told from inside: the people it happened to tell it. The Taino room's
   plain sign for 1492 is the model. A catastrophe gets a sober room with
   people and choices, and no joke.
4. Nothing contrived (Jon, 2026-11-03: "try to avoid things that are
   contrived"). The place gives the way through: a wall of earth, the
   mountains, a sea. No lever that needs a story to say why it opens a
   gate, and no symbolic door.
5. Faithful and entertaining (Jon, 2026-11-04: "Don't be afraid of puns.
   Puns are good. Just make them good puns. History is messy. We are going
   to do our best to be faithful and entertaining. ... We can be bolder and
   confront reality. We just need to be careful to observe reality, and not
   define it."). Good puns on the famous; hard facts said plainly, with who
   did what; evidence with its limits ("may be the oldest quipu"), and a
   legend called a legend.
6. Levels, not shafts (Jon, 2026-11-04): platforms and rooms in levels;
   ladders only where nothing else will do. A new room uses the shapes
   above, and a room of the grid is 2800 by 640.
7. Names a player knows. A native name gets the familiar one beside it the
   first time it appears (Boriken, Puerto Rico; Ayiti, Haiti and the
   Dominican Republic). Each room has its blurb: where, when, one fact.
8. Reuse before you draw (Jon, 2026-11-04: "we can reuse assets, I saw we
   made a new cassowary rather than reuse the existing one, it would have
   been fine to do that if the asset fits well. I.e. we can reuse lots of
   ninja dimension stuff for japan, but make sure its not all ninjas - we
   do have respect for history."). Before an art brief names a new
   creature, prop or biome, search the renderer's targets and the
   character catalog for one that fits (`cassowary` existed when
   `cassowary_history` was drawn). Reuse it when it fits the place and the
   time; draw a new one only when nothing fits. Another dimension's art may
   dress a History room (the ninja village's houses, tea house, storehouse,
   bridge and kiln for Edo), but the room is still history: its people and
   its signs are real, and a borrowed joke enemy is at most one of many.

### Care and sources

- A region is not a step on a ladder from primitive to advanced. At any date people live in many
  places. An empty cell does not say that nobody lived there.
- A vertical or diagonal way is a claim of contact. Check the contact before you write its words.
- **Comic:** boasts of rulers, faulty archives, historians. **Reflective:** famine, debt, conquest.
  **Sober:** enslavement, genocide, forced removal. Suffering is not a joke, an enemy resource or a
  quiz. Show resistance, survival and care.
- Do not say "discovered" without the viewpoint. Show a society before and after an outsider comes.
- People who lived centuries apart can meet only as parody or as guests of Clio. Mark that.
- Say when scholars disagree, and what kind of evidence there is. Do not turn a fact into an opinion.
- For Indigenous histories and living cultures use work from the people themselves. A general
  textbook is not enough for a costume, a ritual or a sacred symbol.
- The Evil dimension does not take the place of an accurate history of Nazi rule.

Starting sources: the [source register](../../related-work/history-atlas-sources-and-provenance.md).

### Ideas for mechanics

- The Yam relay as fast travel along the steppe (a horse at each station).
- Herodotoss's tall tales as false signs (a sign that lies, as in the Art
  dimension's stacks), and Clio's archive: three accounts of one event, side
  by side (the Crusades, 1948, 1857, Waitangi).
- Mansa Moolah's gold: give it away and the price of things in the shops
  falls.
- The monsoon as a switch of the season: the dhow sails one way in summer
  and the other way in winter.
- A crop, a coin or a script that travels: the player meets the same thing
  in several rooms (the potato in the Andes, Ireland and the market of the
  Columbian exchange; cowries in the Maldives and Benin; the alphabet at
  Ugarit, Tyre and the classical shore).
- The ballgame's rubber ball, the stone money of Yap, the cowrie and the
  silver of Potosí as the dimension's currencies, each in its own place.

## Open

Parked until Jon asks. The ideas that are not built: the revolutions (1776, 1789, the liberators),
the world wars, decolonization and the Cold War, the present, the nations of North America, Hawaii
and Mabo 1992, Persia and Baghdad, the Indian Ocean. The atlas has the places and their links.
