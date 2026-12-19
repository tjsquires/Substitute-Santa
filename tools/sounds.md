# Sounds: where every file comes from

`tools/build_sounds.sh` builds everything listed here from the raw downloads in
`sounds_raw/` (rebuild one key with `tools/build_sounds.sh sfx/bells`). The cuts
are plain: trim, short fades, mono for positioned sounds, one gain to a
loudness target, and an equal-power crossfade at each loop point. Nothing is
EQ'd, compressed or pitch-shifted, except `sfx/fire` (a high shelf and a peak
limiter; see its entry). Music is documented separately in
`tools/music.md`.

## Licenses

- **Sonniss GDC Game Audio Bundles (2015 to 2019).** Royalty-free, commercial
  use allowed, no attribution required. You may **not** redistribute the raw
  files as loose sound effects. A release packs `sounds/` into the encrypted
  `sounds.pak` (`pack = true` in Cargo.toml), which is fine. `sounds_raw/` must
  never ship. The files came from the per-pack sample folders on the mirror at
  `https://ftpmirror.your.org/pub/misc/sonniss<year>/individual/` (2015 is
  `.../sonniss/individual/`).
- **Freesound CC0 1.0.** Public domain dedication; no attribution required.
  Each sound page was checked for the CC0 link before downloading. The files
  are the site's HQ previews (128 kbps MP3). The log is
  `sounds_raw/freesound/_licenses.tsv`.
- **ElevenLabs sound generation.** Generated with the account behind the
  Pick me Up key, which is on a paid plan, so commercial use is allowed.
  The prompts are logged in `sounds_raw/elevenlabs/_prompts.jsonl`.

## Levels

Loudness is measured in LUFS. Beds and steady loops use integrated loudness:

| Group | Keys | LUFS |
|---|---|---|
| Beds | wind | -30 |
| Beds | room | -32 |
| Loops | bells, fire, plate, wrap | -26 |
| Loops | tree, purr, star | -24 |
| Beacon | chimney | -21 |
| Hazards | plane, geese | -20 |
| Hazards | drone | -17 |

One-shots use their loudest 400 ms ("max momentary"):

| Group | Keys | LUFS |
|---|---|---|
| Hazards and hits | hit, crash, bark, yowl | -14 |
| | bounce, treetops, growl, hiss, whoosh | -15 |
| | gust, kid, stairs, mrrp | -16 |
| Actions | land, takeoff, down, present, munch | -17 |
| | up, yard, treat, star_get | -18 |
| Soft | church, wall | -20 |
| | text | -24 |
| | step | -26 |

Every file is kept under -1.5 dBTP. Very clicky sounds (bonk, crunches,
footsteps) hit that peak ceiling before reaching their target. They come out
2 to 5 dB under it rather than being limited. The build prints the real
figure for each key.

## Flight

### sfx/bells
Loop, stereo, 8.00 s.
- **Source:** Freesound 877651 "Sleigh bells Loop 120 BPM double", CC0. https://freesound.org/s/877651/
- **Cut:** 1.03 to 9.08 s (16 beats), with a 50 ms crossfade placed in the decay between shakes.
- **Description:** Real sleigh bells shaken in a steady trot, with an accent every half second. The game bends the pitch with speed.

### amb/wind
Loop, stereo, 21.53 s.
- **Source:** Sonniss 2018, Soundrangers - Wind, `wind_blustery_08_loop.wav`.
- **Cut:** The whole file. It is already a seamless loop.
- **Description:** Steady cold wind rushing past.

### sfx/chimney
Loop, positioned (mono), 2.00 s.
- **Sources:**
  - Sonniss 2018, The Sound Keeper - Small Fire, `sm-fire-firewood-small-03-DPAmono.wav`, cut 3.0 to 5.1 s with a 0.1 s crossfade.
  - Freesound 452379 "Small Bell #2", CC0, the first 1.2 s laid 50 ms in, at -5 dB against the fire.
- **Description:** A small wood fire crackling, with one bright little bell ping on every loop. This is the beacon to fly toward.
- **Note:** Raised 3 dB (from -24 to -21 LUFS). The old cut (6.0 to 8.1 s) had one crackle 5 dB above everything else and was already at the peak ceiling, so the cut moved to a steadier stretch of the same fire. The bell sits at the same level against the fire as before. The previous file is kept at `sounds_raw/alt/chimney_prev.ogg`.

### sfx/plane
Loop, positioned (mono), 8.00 s.
- **Source:** Sonniss 2019, Sound Spark LLC - Ambisonic Airplane Cessna 172, `Airplane_Small_Propeller_Cessna172_Flying_Landing_Approach.wav`.
- **Cut:** 20.0 to 28.5 s, with a 0.5 s crossfade.
- **Description:** A small propeller plane droning at steady throttle.
- **Level:** 5 dB hot, through a limiter. The game plays it 5 dB down and brings it up as it gets close (or cross, for the trill).

### sfx/geese
Loop, positioned (mono), 6.00 s.
- **Source:** Sonniss 2016, ShapingWaves - Wendland Autumn, `SW008_..._Big_Goose_Swarm_Passing_Overhead_Light_Wind.wav`.
- **Cut:** 48.5 to 55.0 s (the loudest stretch of the flock), with a 0.5 s crossfade.
- **Description:** A big flock of wild geese honking overhead.
- **Level:** 5 dB hot, through a limiter. The game plays it 5 dB down and brings it up as it gets close (or cross, for the trill).

### sfx/drone
Loop, positioned (mono), 7.75 s.
- **Source:** Sonniss 2018, Pole Position - Drone DJI Spreading Wings S900, `Drone_S900_t4_ext_startup_steady_rpms_shutdown_stationary_MKH8060.wav`.
- **Cut:** 38.50 to 46.75 s (full revs, the steadiest stretch), with a 0.5 s crossfade.
- **Description:** A big six-rotor camera drone, about the size of a delivery one. Strongest around 244 and 730 Hz.
- **Level:** about -18 LUFS, hotter than the other hazards, and the game turns it down to 0.7, since TJ found it overwhelming any louder.

### sfx/drone_down
One-shot, positioned (mono), 1.87 s.
- **Sources:**
  - The same S900 recording shutting down, cut 47.20 to 48.80 s.
  - Sonniss 2018, The Sound Pack Tree - Dropping Things, `5970 - Drop Cardboard Box On Thick Carpet 01.wav`, cut 0 to 0.62 s, laid at +1.25 s.
  - Fokshtein `Snow Impact Stomp Hard.wav`, cut 2.78 to 3.25 s, laid at +1.27 s.
- **Description:** The rotors wind down, then its box lands in the snow.

### sfx/gust
One-shot, positioned (mono), 4.50 s.
- **Source:** Sonniss 2016, Pole Position - Snow & Ice Textures, `snow_ambience_wind_strong_08_gusty.wav`.
- **Cut:** 16.25 to 20.75 s, with a 1.0 s fade-in and a 1.5 s fade-out.
- **Description:** One strong gust swelling up and dying away.

### sfx/whoosh
One-shot, positioned (mono), 1.70 s.
- **Source:** Sonniss 2015, Coll Anderson - Sliding Whoosh By, `EFX SD Sliding Whoosh By 06.wav`.
- **Cut:** 1.5 to 3.2 s, with a 0.3 s fade-in and a 0.4 s fade-out.
- **Description:** A near miss. Air rushes past and peaks at the pass.

### sfx/hit
One-shot, stereo, 0.60 s.
- **Source:** Sonniss 2015, Coll Anderson - Slapstick Comedy, `EFX SD Heads Hit Together 02.wav`.
- **Cut:** 0.05 to 0.65 s.
- **Description:** A cartoon slapstick bonk, for a collision.

### sfx/bounce
One-shot, stereo, 1.56 s.
- **Source:** Sonniss 2015, Coll Anderson - Slapstick Comedy, `EFX INT Goofy Spring Bounces 04.wav`.
- **Cut:** 2.74 to 4.30 s (the second boing).
- **Description:** A goofy spring boing, for bouncing off a roof.

### sfx/crash
One-shot, stereo, 0.77 s.
- **Sources:**
  - Sonniss 2019, InspectorJ - Wooden Fence Destruction, `WoodenFence_Thud_Multi_1.wav`, cut 0.0 to 0.45 s.
  - Sonniss 2018, Alexander Fokshtein - Snow Steps, `Snow Slide Medium .wav`, cut 3.80 to 4.45 s, laid at +0.12 s, -2 dB.
- **Description:** A wooden thud into a wall, then snow sliding off.

### sfx/treetops
One-shot, stereo, 1.10 s.
- **Sources:**
  - Sonniss 2019, BlueZone - Wood, `Bluezone_BC0254_wood_crushing_branches_001_001.wav`, cut 0.05 to 0.80 s.
  - Snow Slide Medium, cut 2.70 to 3.35 s, laid at +0.45 s, -4 dB.
- **Description:** Branches crunching, then snow falling off them.

### sfx/trees
One-shot, mono, 0.64 s.
- **Source:** ElevenLabs sound generation, `low_pine.mp3`. Prompt: "Pine branches whipping quickly past and brushing against a wooden sleigh, one fast close swish with needles, no wind, no music". 1.2 s, prompt influence 0.6. TJ's pick of five.
- **Cut:** 0.21 to 0.85 s, so it hits right away. Loud on purpose: it's the pull up now sound.
- **Alternates:** `low_scrape`, `low_twigs`, `low_reindeer` and `low_bells` in `sounds_raw/elevenlabs/`, and `trees_leaves_twig.ogg` in `sounds_raw/alt/`.
- **Description:** Pine branches whipping past. The warning before `sfx/treetops`: the game plays it, always the same, while you're low and still going down.

### sfx/land
One-shot, stereo, 0.87 s.
- **Sources:**
  - Fokshtein `Snow Impact Stomp Hard.wav`, cut 2.78 to 3.25 s.
  - Snow Slide Medium, cut 1.10 to 1.60 s, laid at +0.05 s, -6 dB.
  - Freesound 369506 "Sleigh bells hit", CC0, cut 0 to 0.85 s, laid at +0.02 s, -4 dB.
- **Description:** A crunchy landing on a snowy roof, with a jingle.

### sfx/takeoff
One-shot, stereo, 2.30 s.
- **Sources:**
  - Coll Anderson Sliding Whoosh By 06, cut 0.3 to 2.6 s.
  - Freesound 478601 "Sleigh Bells Shaking", CC0, cut 9.0 to 10.8 s, laid at +0.3 s, -3 dB.
- **Description:** A rising whoosh with the bells shaking hard.

### sfx/church
One-shot, stereo, 7.00 s.
- **Source:** Freesound 857937 "Church Bell - Bb4", CC0.
- **Cut:** 0 to 7 s, faded out over the last 3 s.
- **Description:** One toll of a big church bell, for the hour.

### sfx/text
One-shot, mono, 0.40 s.
- **Source:** Freesound 708216 "Smart Phone Vibration - Short - Wood Surface - MONO" by metaxis, CC0. https://freesound.org/s/708216/
- **Cut:** 3.76 to 4.16 s: one buzz, 5 ms fade in, 50 ms fade out.
- **Description:** A phone buzzes once on a wooden table. No chime. It plays for Santa's texts and when a practice lesson pops up.
- **Note:** This replaced a double buzz on glass followed by a message chime, which was too loud and annoying. That version is kept at `sounds_raw/alt/text_prev.ogg`.

### sfx/yard
One-shot, stereo, 1.75 s.
- **Sources:** Freesound 693344 "Glock-C4" and 693350 "Glock-E4", CC0. The first 1.6 s of each, with E at +0.15 s.
- **Description:** Two glockenspiel notes going up: you've reached the yard.

### UI keys (sfx/alt, alt_good, low, heart_lost, heart_gain, score)
These keep the synth placeholders from `src/sound.rs`. They are pitch-coded signals: alt is a short neutral tick whose pitch the game bends with altitude, and the others sit at fixed pitch roles. A recording would blur that. TJ tried a fuller synth ping and an ElevenLabs marimba for alt (`alt_marimba.ogg` in `sounds_raw/alt/`) and went back to this one, a bit louder. They can move to a recorded set of glockenspiel notes later if you want, but only all together.

### sfx/star
Loop, positioned (mono), 2.50 s.
- **Source:** Freesound 660493 "Chimes Sparkle" by lukabea, CC0. https://freesound.org/s/660493/
- **Cut:** 19.0 to 21.8 s (the densest, steadiest stretch), with a 0.3 s crossfade.
- **Description:** Small chimes sparkling steadily, high and tonal. This is the Christmas Eve star to fly toward. It's brighter and less rhythmic than the sleigh bells, and has no low bell like the chimney.
- **Note:** The source is stereo, folded to mono.
- **Level:** about -21 LUFS, through a limiter, since it was too quiet to find.

### sfx/star_get
One-shot, mono, 1.10 s.
- **Source:** Sonniss 2018, The Chris Alan - Musical Oddities, `BELL TREE UP DOWN ERIE STYLISTIC VARIOUS SPEED LENGTH.wav`.
- **Cut:** 68.15 to 69.25 s, with a 0.4 s fade out: one upward stroke from silence to the top bells.
- **Description:** A bell tree run rising and ringing: catching the star, which stops the clock. It uses the same recording as `sfx/present`, but `present` is a downward stroke.

## House

### amb/room
Loop, stereo, 5.31 s.
- **Sources:**
  - Freesound 412751 "ticking of the clock 01", CC0, cut 0.20 to 5.53 s (exactly 20 ticks), with a 20 ms crossfade in the silence before a tick.
  - Sonniss 2015, Giorgio Riolo - Silentscapes, `SFXW001_indoor_roomtone_entrance hall.wav`, cut 4.0 to 9.81 s with a 0.5 s crossfade, laid 10 dB under the clock.
- **Description:** A quiet house at night with a ticking clock.

### sfx/down
One-shot, stereo, 1.95 s.
- **Sources:**
  - Sonniss 2017, SoundBits - Drag & Slide, `HeavyWood_Sliding_on_ForestFloor_01_04.wav`, cut 0.55 to 1.95 s.
  - Sonniss 2017, Double Trouble Audio - Wood Impacts and Debris, `Rustles - Pile, Debris 22.wav`, cut 0 to 0.66 s, laid at +1.2 s, -6 dB.
  - Sonniss 2019, Red Libraries - Bodyfall, `RL_bodyfall_Wood_Rustic_M2_Distant_Mono_Soft_Impact_07.wav`, cut 0 to 0.55 s, laid at +1.4 s.
- **Description:** A scraping slide down the chimney, a little soot, and a soft landing.

### sfx/up
One-shot, stereo, 1.50 s.
- **Sources:**
  - HeavyWood_Sliding, cut 2.5 to 4.0 s.
  - Rustles - Pile, Debris 22, cut 0 to 0.66 s, laid at +0.6 s, -10 dB.
- **Description:** A scrape back up the chimney, with a trickle of soot.

### sfx/fire
Loop, positioned (mono), 12.00 s.
- **Source:** Sonniss 2018, The Sound Keeper - Small Fire, `sm-fire-firewood-small-03-DPAmono.wav`.
- **Cut:** 1.5 to 14.5 s, with a 1.0 s crossfade.
- **Processing:** A +12 dB high shelf at 1.5 kHz (Q 0.7), then a fast limiter at -3 dBFS (2 ms attack, 40 ms release). The limiter only catches the biggest pops, about 8 of the 1,300 10 ms windows.
- **Description:** A small wood fire crackling in the fireplace, with crisp pops over a warm low body.
- **Note:** This is the same fire as the chimney beacon but a longer stretch, without the bell. The Burning House low-intensity fire was tried first, but it is mostly a quiet roar under rare crackles.
- **Why the EQ:** The plain take is nearly all low thump: above 1.5 kHz it sat 21 dB under the whole. The engine muffles a sound behind you with a 900 Hz lowpass, and that changed nothing (-26.0 to -26.2 LUFS), so you couldn't hear the fire go behind you. With the shelf, the crackle is about 9 dB louder, and the lowpass takes it away (-26.1 to -27.6 LUFS, and the pops are gone). At the same -26 LUFS, the low body is 1.5 dB quieter than before. A bigger shelf would make the muffle stronger but thin the body more: +15 dB gives a 2.7 LU drop with the body 3.5 dB down. Without the limiter, the boosted pops would hit the -1.5 dBTP ceiling 8 dB under the target. The previous file is kept at `sounds_raw/alt/fire_prev.ogg`.

### sfx/tree
Loop, positioned (mono), 3.80 s.
- **Sources:**
  - Sonniss 2015, Detunized - HumBuzz, `HumBuzz-Hum-17.wav`, cut 0.4 to 2.4 s, looped twice, -8 dB.
  - Sonniss 2015, Eiravaein Works - Vaeyan II, `Apparel,bracelet,silver,ceramic,glass,...,bright,alternate.M.wav`, cut 0 to 0.5 s, laid at +0.3 s.
  - Sonniss 2016, George Karagioules - Source Collection, `Wine Glass Hit Higher Pitch.wav`, cut 2.90 to 4.40 s (the soft hit), laid at +2.2 s, -6 dB.
- **Description:** A faint electric hum from the tree lights, an ornament tinkle, and a soft glass ping.

### sfx/plate
Loop, positioned (mono), 2.20 s.
- **Source:** Sonniss 2016, 3maze - The Kitchen, `moving_china_plates_002.wav`. Two clinks: 5.42 to 5.90 s, laid at 0.02 s, and 0.08 to 0.52 s, laid at 1.2 s and -3 dB. The rest is silence.
- **Description:** A china plate of cookies clinks softly about once a second (gaps of 1.18 s and 1.02 s, so it doesn't tick like a clock). The clinks are as loud as in the old 5 s loop.

### sfx/purr
Loop, positioned (mono), 8.00 s, **FLAC**.
- **Source:** Freesound 508688 "SND_CatPurring_Loop_01", CC0.
- **Cut:** 2.0 to 10.5 s, with a 0.5 s crossfade.
- **Description:** A cat purring contentedly.
- **Note:** Saved as lossless 16-bit FLAC (248 KB). Vorbis left a faint step at the seam of this smooth, low sound.
- **Level:** 5 dB hot, through a limiter. The game plays it 5 dB down and brings it up as it gets close (or cross, for the trill).

### sfx/hiss
One-shot, positioned (mono), 0.67 s.
- **Source:** Freesound 395917 "Very angry cat" by locontrario23, CC0. https://freesound.org/s/395917/ A real house cat, recorded on a phone. The file holds three hisses with silence between them.
- **Cut:** 0.295 to 0.965 s (the first hiss), with a 3 ms fade-in and a 120 ms fade-out. It starts 10 ms before the hiss's sharp onset and ends where the hiss has died away. There is no meow or growl tail.
- **Description:** One short, sharp hiss. It plays where the cat is when you walk toward him on the living-room floor, as a warning before you step on him.
- **Note:** This replaces the synth noise placeholder in `src/sound.rs`. Several CC0 "cat hissing" uploads were left out because their descriptions say a person made the sound (819958, 826834, 346310, 455495). Freesound 146963 "catHisses1", already downloaded, swells in slowly rather than starting sharp. Freesound 874259 "House Cats - Hiss" (CC0) is the next best real hiss but has a softer start.

### sfx/yowl
One-shot, positioned (mono), 0.92 s.
- **Source:** Freesound 682082 "Cat Yowl 5", CC0.
- **Cut:** 0.03 to 0.95 s.
- **Description:** One sharp, annoyed cat yowl.

### sfx/mrrp
One-shot, positioned (mono), 0.85 s.
- **Source:** Freesound 668825 "Cat trill 4" by MBPL, CC0. https://freesound.org/s/668825/
- **Cut:** 0 to 0.85 s (the whole trill), with an 80 ms fade-out. The two sides are averaged to mono, because the usual downmix peaks just over full scale on this hot recording.
- **Description:** A house cat's short, soft "mrrp" trill, not a meow. It plays where the cat is when it gets up to pad somewhere new.
- **Note:** Peaks at the ceiling about 2.4 dB under its -16 LUFS target.
- **Level:** 5 dB hot, through a limiter. The game plays it 5 dB down and brings it up as it gets close (or cross, for the trill).

### sfx/growl
One-shot, positioned (mono), 1.60 s.
- **Source:** Sonniss 2015, Coll Anderson - Dog, `EFX INT Mutt Growl 42 B.wav`.
- **Cut:** 0 to 1.6 s.
- **Description:** A dog's low warning growl.

### sfx/bark
One-shot, positioned (mono), 1.15 s.
- **Source:** Sonniss 2019, Bart Kamski - Dogs - game ready, `Dog_big_close_barking_3-011.wav`.
- **Cut:** 0.15 to 1.30 s.
- **Description:** Three quick barks from a big dog.

### sfx/treat
One-shot, positioned (mono), 2.30 s.
- **Sources:**
  - Freesound 398730 "dog - eat - treat - grab", CC0, cut 0.10 to 0.36 s.
  - Freesound 456376 "Chewing Dog Eats Crunchy Crackers", CC0, cut 7.0 to 9.0 s, laid at +0.3 s.
- **Description:** The dog snaps up the treat and crunches it.

### sfx/stairs
Loop, positioned (mono), 6.01 s.
- **Sources:**
  - Sonniss 2018, The Sound Pack Tree - Footstep Loops, `1879 - Footsteps - Wooden Stairs - Down - 80 fpm - Loop.wav`, cut 0.10 to 6.14 s (exactly 8 steps), with a 30 ms crossfade.
  - Sonniss 2019, Coll Anderson - House Library Add Ons, `EFX CTM Floor Board Creak 03 A.wav`. Creaks at 0.45 to 1.30 s and 6.00 to 7.30 s, laid at 0.85 s and 3.85 s, -4 dB.
- **Description:** Someone coming slowly down creaky wooden stairs.
- **Level:** 5 dB hot, through a limiter. The game plays it 5 dB down and brings it up as it gets close (or cross, for the trill).

### sfx/kid
One-shot, positioned (mono), 1.45 s.
- **Source:** ElevenLabs sound generation, `kid_sfx_c.mp3`. Prompt: "Drowsy little child voice, just woken up, quietly asking "Mom?" once, a little hopeful, quiet hallway at night". 2 s, prompt influence 0.7.
- **Cut:** 0 to 1.45 s, with a 0.25 s fade-out.
- **Description:** A sleepy child calls "Mom?" from the top of the stairs.
- **Checks:** Speech-to-text hears "Mom?". The pitch rises from about 300 to 590 Hz, a child's range with a rising question.
- **Alternates:**
  - `kid_sfx_a` and `kid_sfx_b`, from the prompt "A sleepy young kid at the top of the stairs at night softly calls out one word, "Mom?", drowsy and quiet, inside a quiet house".
  - Freesound 184748 "MOMMY!", CC0, but loud and worried.
- **Note:** ElevenLabs refused to design a child voice for text-to-speech (safety filter). Sound generation was used instead.

### sfx/present
One-shot, positioned (mono), 2.05 s.
- **Sources:**
  - Sonniss 2017, The Soundcatcher - Paperlife, `Paper_Rustling_Movement_Handling_50.wav`, cut 1.45 to 1.98 s, -2 dB.
  - Sonniss 2018, The Sound Pack Tree - Dropping Things, `5970 - Drop Cardboard Box On Thick Carpet 01.wav`, cut 0 to 0.62 s, laid at +0.35 s.
  - Sonniss 2018, The Chris Alan - Musical Oddities, `BELL TREE UP DOWN ERIE STYLISTIC VARIOUS SPEED LENGTH.wav`, cut 21.9 to 23.4 s, laid at +0.55 s, -4 dB.
- **Description:** Wrapping paper rustles, the box is set down, and a bell-tree shimmer plays.

### sfx/wrap
Loop, positioned (mono), 3.50 s.
- **Source:** Sonniss 2018, SoundBits - Rummage, `Backpack 02.wav` (tagged "Rummage, Bags, Backpack, Search through, Paper rustle").
- **Cut:** 2.5 to 6.2 s, with a 0.2 s crossfade. One continuous take, nothing laid on top.
- **Description:** Hands digging through a fabric bag. Wrapped things inside shift and rustle, and the loop starts on a paper rustle like a gift coming out. Plays at the tree while the present key is held.
- **Note:** The zip open and close at the ends of the take are left out. The earlier paper-rustle version is kept at `sounds_raw/alt/wrap_paper.ogg`.

### sfx/munch
One-shot, stereo, 1.65 s.
- **Source:** Freesound 797763 "cookie_crunch", CC0.
- **Cut:** 2.40 to 4.05 s.
- **Description:** One crunchy cookie bite and a couple of chews.

### sfx/step
One-shot, positioned (mono), 0.35 s.
- **Source:** Sonniss 2018, The Sound Pack Tree - Footstep Loops, `1806 - Footsteps - Sneakers on Carpet - 90 fpm - Loop.wav`.
- **Cut:** 1.40 to 1.75 s.
- **Description:** One soft footstep on carpet.

### sfx/wall
One-shot, stereo, 0.50 s.
- **Source:** Red Libraries `RL_bodyfall_Wood_Rustic_M2_Distant_Mono_Soft_Impact_07.wav`.
- **Cut:** 0 to 0.5 s.
- **Description:** A soft, muffled thud, for bumping into a wall or furniture.

## Alternates already downloaded (in sounds_raw/)

- **Plane:** Timothy McHugh, Over Head Aircraft, `Spitfire Mark XIX-03.wav`, a lower and rounder engine. Also Fox Audio `Night_Plane_Passbys_03.wav`.
- **Geese:** Sound Ex Machina, Animal Farm, `Gooses honking and moving around the yard.wav`, a closer, farmyard sound.
- **Church:** Freesound 479985 "Short Bell Tolls", CC0 (the last toll is at 22.05 to 23.3 s).
- **Fire:** Pole Position, Burning House, `Burning_House_t4_Fire_low_intensity_with_crackling_MKH8060.wav`, more roar and fewer crackles.
- **Wrap (sack sound):** `sounds_raw/alt/` holds three loops to compare against `sfx/wrap`. `wrap_burlap.ogg` is Freesound 517849 "TELV 152 Burlap Bag Rustles" (CC0), cut 2.2 to 5.1 s: a heavy burlap sack grabbed about every 1.2 s, with quiet between. `wrap_backpack_handling.ogg` is Sonniss 2019, Borg Sound - Bag Foley, `Bag Foley_Backpack small,Ikea_Polyester_Prescence.wav`, cut 10.1 to 13.8 s: softer polyester bag handling with no paper. `wrap_paper.ogg` is the previous layered paper loop. Freesound 540850 "searching through bag" (a keychain jangles) and 344705 "Burlap_cloth_rub_scratch" are downloaded but unused.
- **Text (single buzz):** `sounds_raw/alt/text_buzz_b.ogg` is Freesound 369842 "Cell phone vibrate, in bag backpack" (CC0), cut 0.56 to 1.00 s with a 0.12 s fade out: a muffled buzz, like a phone in a pocket. `sounds_raw/alt/text_pop.ogg` is Freesound 258269 "Mouth pop" (CC0), cut 0 to 0.17 s: one soft pop, no buzz. Both are at -24 LUFS. Freesound 637346 "vibrate single" and 384485 "vibrate wood table" are downloaded but unused.
- **Star:** Freesound 271355 "PB Bar Chimes (long)" (CC0) is a real mark-tree run, but it goes downward. Freesound 373394 "BellTree Stroke2" (CC0) is a sparser bell-tree stroke. Both are downloaded but unused. Sonniss `TextureWindChimeKeys_003.wav` (MatiasMacSD, Feel Textures) (keys hung as a wind chime) is downloaded but not tried.
