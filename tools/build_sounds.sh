#!/usr/bin/env bash
# Builds sounds/sfx/*.ogg and sounds/amb/*.ogg from the raw recordings in
# sounds_raw/. Re-runnable: ./tools/build_sounds.sh  (needs ffmpeg and sox)
# Build one key only:        ./tools/build_sounds.sh sfx/bells
#
# Every sound is a plain cut of a real recording (or two or three laid
# together): trim, short fades, mono for sounds the game places in 3D, one
# gain to a loudness target, and for loops a crossfade at the loop point.
# No EQ, no compression, no pitch changes (the exceptions: sfx/fire gets
# a high shelf and a peak limiter, and whatever goes through `push` a limiter:
# the star, and the sounds the game turns down until they're close). Sources, licenses and the reason
# for each cut: tools/sounds.md.
#
# Licenses: the Sonniss files may not be shipped as loose files; a release
# packs sounds/ into an encrypted sounds.pak (pack = true in Cargo.toml).
# sounds_raw/ is never shipped.
#
# This ffmpeg has no libvorbis, so sox does the Ogg Vorbis encode (q5).
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
S="$ROOT/sounds_raw/sonniss"
F="$ROOT/sounds_raw/freesound"
E="$ROOT/sounds_raw/elevenlabs"
OUT="$ROOT/sounds"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
ONLY="${1:-}"
RATE=48000

# ---------------------------------------------------------------- helpers

# clip <src> <start> <end> <out.wav> <1|2 channels> [fade_in] [fade_out]
# Cut start..end seconds, resample to 48 kHz, set channels, short fades.
clip() {
  local src="$1" s="$2" e="$3" out="$4" ch="$5" fi="${6:-0.005}" fo="${7:-0.01}"
  local d; d="$(awk -v s="$s" -v e="$e" 'BEGIN{printf "%.4f", e-s}')"
  local fos; fos="$(awk -v d="$d" -v f="$fo" 'BEGIN{printf "%.4f", d-f}')"
  ffmpeg -v error -y -ss "$s" -t "$d" -i "$src" \
    -af "aresample=$RATE,afade=t=in:d=$fi,afade=t=out:st=$fos:d=$fo" \
    -ac "$ch" -c:a pcm_f32le "$out"
}

# whole <src> <out.wav> <1|2>: the whole file, untouched but for rate/channels.
whole() {
  ffmpeg -v error -y -i "$1" -af "aresample=$RATE" -ac "$3" -c:a pcm_f32le "$2"
}

# loop <in.wav> <crossfade s> <out.wav>
# The input is the loop plus <crossfade> extra seconds. The extra tail fades
# out over the loop's first <crossfade> seconds while they fade in (equal
# power), so the end of the file runs straight into its start.
loop() {
  local in="$1" xf="$2" out="$3" len body
  len="$(soxi -D "$in")"
  body="$(awk -v l="$len" -v x="$xf" 'BEGIN{printf "%.5f", l-x}')"
  ffmpeg -v error -y -i "$in" -filter_complex "\
[0:a]asplit=2[a][b];\
[a]atrim=0:$body,asetpts=N/SR/TB,afade=t=in:d=$xf:curve=qsin[head];\
[b]atrim=$body,asetpts=N/SR/TB,afade=t=out:d=$xf:curve=qsin[tail];\
[head][tail]amix=inputs=2:duration=first:normalize=0[o]" \
    -map "[o]" -c:a pcm_f32le "$out"
}

# Loudness of a file: "I" = integrated LUFS (beds and steady loops), "M" =
# loudest 400 ms (one-shots and footstep-like loops, so a short hit and a
# long tail compare fairly). Crunchy, clicky sounds (bonks, crunches) can't
# reach their target without clipping; they stop at the peak ceiling instead.
# Prints "<loudness> <true peak dBTP>". Short files are padded for measuring.
measure() {
  ffmpeg -nostats -hide_banner -v info -i "$1" \
    -af "apad=pad_dur=0.5,ebur128=peak=true" -f null - 2>&1 | awk -v mode="$2" '
      /M:/ && /S:/ { for (i = 1; i <= NF; i++) if ($i == "M:") { m = $(i+1) + 0; if (m > mx || mx == "") mx = m } }
      /Integrated loudness:/ { sec = 1 }
      sec && /^ *I:/ { il = $2 }
      /True peak:/ { tp = 1 }
      tp && /^ *Peak:/ { pk = $2 }
      END { printf "%s %s\n", (mode == "I" ? il : mx), pk }'
}

# level <in.wav> <I|M> <target> <out.wav>: one gain to the target (kept under
# -1.5 dBTP). Used on layers before mixing so mix gains are relative loudness.
level() {
  local now pk gain
  read -r now pk < <(measure "$1" "$2")
  gain="$(awk -v t="$3" -v n="$now" -v p="$pk" 'BEGIN{g=t-n; if (p+g > -1.5) g=-1.5-p; printf "%.2f", g}')"
  sox "$1" "$4" gain "$gain"
}

# mix <out.wav> <file@delay_s@gain_db> ...  Lays layers together, no
# normalising; the result is as long as the longest layer.
mix() {
  local out="$1"; shift
  local args=() fil="" n=0 spec f d g
  for spec in "$@"; do
    f="${spec%%@*}"; spec="${spec#*@}"; d="${spec%%@*}"; g="${spec#*@}"
    args+=(-i "$f")
    fil+="[$n:a]adelay=$(awk -v d="$d" 'BEGIN{printf "%d", d*1000}'):all=1,volume=${g}dB[l$n];"
    n=$((n+1))
  done
  local ins=""; for ((i=0; i<n; i++)); do ins+="[l$i]"; done
  ffmpeg -v error -y "${args[@]}" -filter_complex "${fil}${ins}amix=inputs=$n:duration=longest:normalize=0[o]" \
    -map "[o]" -c:a pcm_f32le "$out"
}

# pad <in.wav> <seconds> <out.wav>: silence after, to make a sparse loop.
pad() {
  ffmpeg -v error -y -i "$1" -af "apad=whole_dur=$2,atrim=0:$2" -c:a pcm_f32le "$3"
}

# push <in.wav> <dB> <out.wav> [loop]: louder than its peaks allow, through a
# limiter. A loop goes three times round and keeps the middle, so it still
# runs straight into itself.
push() {
  local in="$1" db="$2" out="$3" n=0 cut=""
  if [[ "${4:-}" == loop ]]; then
    local len; len="$(soxi -s "$in")"
    n=2; cut=",atrim=start_sample=$len:end_sample=$((len*2)),asetpts=N/SR/TB"
  fi
  ffmpeg -v error -y -stream_loop "$n" -i "$in" \
    -af "volume=${db}dB,alimiter=limit=0.7:attack=1:release=60:level=false$cut" \
    -c:a pcm_f32le "$out"
}

# finish <in.wav> <I|M> <target> <key> [flac]: final gain and Ogg Vorbis q5
# encode. "flac" writes a lossless .flac instead, for a smooth loop whose
# seam Vorbis would leave a faint tick in (the purr).
finish() {
  local key="$4" ext="${5:-ogg}" now pk gain dst
  dst="$OUT/$4.$ext"
  mkdir -p "$(dirname "$dst")"
  rm -f "$OUT/$4.ogg" "$OUT/$4.flac" "$OUT/$4.wav"
  read -r now pk < <(measure "$1" "$2")
  gain="$(awk -v t="$3" -v n="$now" -v p="$pk" 'BEGIN{g=t-n; if (p+g > -1.5) g=-1.5-p; printf "%.2f", g}')"
  if [[ "$ext" == flac ]]; then
    sox "$1" -b 16 "$dst" gain "$gain" dither
  else
    sox "$1" -C 5 "$dst" gain "$gain"
  fi
  read -r now pk < <(measure "$dst" "$2")
  printf '%-16s %s %6s (target %s)  peak %6s dBTP  %6.2fs  %sch\n' \
    "$key" "$2" "$now" "$3" "$pk" "$(soxi -D "$dst")" "$(soxi -c "$dst")"
}

want() { [[ -z "$ONLY" || "$ONLY" == "$1" ]]; }
t() { echo "$TMP/$1.wav"; }   # a temp file name

# ------------------------------------------------------------ raw files
SLEIGH_LOOP="$F/877651_Sleigh_bells_Loop_120_BPM_double.mp3"
SLEIGH_SHAKE="$F/478601_Sleigh_Bells_Shaking.mp3"
SLEIGH_HIT="$F/369506_Sleigh_bells_hit.mp3"
SMALL_BELL="$F/452379_Small_Bell_2.mp3"
GLOCK_C="$F/693344_Glock_C4_wav.mp3"
GLOCK_E="$F/693350_Glock_E4_wav.mp3"
CHURCH="$F/857937_Church_Bell_Bb4.mp3"
VIBRATE="$F/708216_Smart_Phone_Vibration_Short_Wood_Surface_MONO.mp3"
CLOCK="$F/412751_ticking_of_the_clock_01_wav.mp3"
PURR="$F/508688_SND_CatPurring_Loop_01_wav.mp3"
YOWL="$F/682082_Cat_Yowl_5_wav.mp3"
MRRP="$F/668825_Cat_trill_4.mp3"
HISS="$F/395917_Very_angry_cat.mp3"
DOG_GRAB="$F/398730_dog_eat_treat_grab_wav.mp3"
DOG_CHEW="$F/456376_Chewing_Dog_Eats_Crunchy_Crackers.mp3"
COOKIE="$F/797763_cookie_crunch.mp3"
CHIMES="$F/660493_Chimes_Sparkle.mp3"
KID="$E/kid_sfx_c.mp3"
PINE="$E/low_pine.mp3"

WIND_LOOP="$S/sonniss2018/Soundrangers - Wind/wind_blustery_08_loop.wav"
SNOW_WIND="$S/sonniss2016/Pole Position Production - The Snow & Ice Textures Library/snow_ambience_wind_strong_08_gusty.wav"
FIREWOOD="$S/sonniss2018/The Sound Keeper - Small Fire/sm-fire-firewood-small-03-DPAmono.wav"
CESSNA="$S/sonniss2019/Sound Spark LLC _ Ambisonic Airplane Cessna 172/Airplane_Small_Propeller_Cessna172_Flying_Landing_Approach.wav"
GEESE="$S/sonniss2016/ShapingWaves -  WENDLAND AUTUMN/SW008_Wendland_Autumn_Open_Field_Big_Goose_Swarm_Passing_Overhead_Light_Wind.wav"
WHOOSH="$S/sonniss/Coll Anderson - Sliding Whoosh By/EFX SD Sliding Whoosh By 06.wav"
BONK="$S/sonniss/Coll Anderson - Slapstick Comedy/EFX SD Heads Hit Together 02.wav"
BOING="$S/sonniss/Coll Anderson - Slapstick Comedy/EFX INT Goofy Spring Bounces 04.wav"
FENCE_THUD="$S/sonniss2019/InspectorJ - Wooden Fence Destruction/WoodenFence_Thud_Multi_1.wav"
SNOW_SLIDE="$S/sonniss2018/Alexander Fokshtein - Snow Steps/Snow Slide Medium .wav"
SNOW_STOMP="$S/sonniss2018/Alexander Fokshtein - Snow Steps/Snow Impact Stomp Hard.wav"
S900="$S/sonniss2018/Pole Position - Drone DJI Spreading Wings S900/Drone_S900_t4_ext_startup_steady_rpms_shutdown_stationary_MKH8060.wav"
BRANCHES="$S/sonniss2019/BlueZone - Wood Sound Effects/Bluezone_BC0254_wood_crushing_branches_001_001.wav"
ROOMTONE="$S/sonniss/Giorgio Riolo - SILENTSCAPES/SFXW001_indoor_roomtone_entrance hall.wav"
DRAG="$S/sonniss2017/SoundBits - Drag & Slide/HeavyWood_Sliding_on_ForestFloor_01_04.wav"
DEBRIS="$S/sonniss2017/Double Trouble Audio - Wood Impacts and Debris/Rustles - Pile, Debris 22.wav"
SOFT_THUD="$S/sonniss2019/Red Libraries - Bodyfall/RL_bodyfall_Wood_Rustic_M2_Distant_Mono_Soft_Impact_07.wav"
HUM="$S/sonniss/Detunized - HumBuzz/HumBuzz-Hum-17.wav"
TINKLE="$S/sonniss/Eiravaein Works - Vaeyan II/Apparel,bracelet,silver,ceramic,glass,leather,shake,single,bright,alternate.M.wav"
WINE_GLASS="$S/sonniss2016/George Karagioules - The Source Collection SFX Pack/Wine Glass Hit Higher Pitch.wav"
CHINA="$S/sonniss2016/3maze -  The Kitchen/moving_china_plates_002.wav"
GROWL="$S/sonniss/Coll Anderson - Dog/EFX INT Mutt Growl 42 B.wav"
BARK="$S/sonniss2019/Bart Kamski - Dogs - game ready/Dog_big_close_barking_3-011.wav"
STAIRS="$S/sonniss2018/The Sound Pack Tree - Footstep Loops/1879 - Footsteps - Wooden Stairs - Down - 80 fpm - Loop.wav"
CREAK="$S/sonniss2019/Coll Anderson - House Library Add Ons/EFX CTM Floor Board Creak 03 A.wav"
CARPET="$S/sonniss2018/The Sound Pack Tree - Footstep Loops/1806 - Footsteps - Sneakers on Carpet - 90 fpm - Loop.wav"
PAPER="$S/sonniss2017/The Soundcatcher - Paperlife/Paper_Rustling_Movement_Handling_50.wav"
BOX="$S/sonniss2018/The Sound Pack Tree - Dropping Things/5970 - Drop Cardboard Box On Thick Carpet 01.wav"
RUMMAGE="$S/sonniss2018/SoundBits - Rummage/Backpack 02.wav"
BELL_TREE="$S/sonniss2018/The Chris Alan - Musical Oddities - Bells, Whistles, Horns, Percussion and More/BELL TREE UP DOWN ERIE STYLISTIC VARIOUS SPEED LENGTH.wav"

echo "key              loudness            peak            length"

# ============================================================== flight

# Sleigh bells shaken in a steady 120 bpm trot (accent every half second).
# Eight seconds = 16 beats, cut 30 ms before a beat so the 50 ms crossfade
# sits in the decay between shakes. The game bends its pitch with speed.
if want sfx/bells; then
  clip "$SLEIGH_LOOP" 1.03 9.08 "$(t bells_raw)" 2 0.005 0.005
  loop "$(t bells_raw)" 0.05 "$(t bells)"
  finish "$(t bells)" I -26 sfx/bells
fi

# Cold wind rushing past. The source is already a seamless 21.5 s loop, so
# it is used whole.
if want amb/wind; then
  whole "$WIND_LOOP" "$(t wind)" 2
  finish "$(t wind)" I -30 amb/wind
fi

# The house to go to: two seconds of a small wood fire crackling, with one
# small metal bell ping at the top of each loop.
if want sfx/chimney; then
  clip "$FIREWOOD" 3.0 5.1 "$(t chim_fire_raw)" 1
  loop "$(t chim_fire_raw)" 0.1 "$(t chim_fire_l)"
  level "$(t chim_fire_l)" I -25 "$(t chim_fire)"
  clip "$SMALL_BELL" 0.0 1.2 "$(t chim_bell_raw)" 1 0.002 0.3
  level "$(t chim_bell_raw)" M -20 "$(t chim_bell)"
  mix "$(t chim_mix)" "$(t chim_fire)@0@0" "$(t chim_bell)@0.05@-5"
  ffmpeg -v error -y -i "$(t chim_mix)" -af "atrim=0:2.0" -c:a pcm_f32le "$(t chimney)"
  finish "$(t chimney)" I -21 sfx/chimney
fi

# A small propeller plane (Cessna 172) droning at a steady throttle.
if want sfx/plane; then
  clip "$CESSNA" 20.0 28.5 "$(t plane_raw)" 1
  loop "$(t plane_raw)" 0.5 "$(t plane)"
  level "$(t plane)" I -20 "$(t plane_l)"
  push "$(t plane_l)" 5 "$(t plane_p)" loop
  finish "$(t plane_p)" I -15 sfx/plane
fi

# A big flock of geese honking as it passes overhead (the loudest 6 s).
if want sfx/geese; then
  clip "$GEESE" 48.5 55.0 "$(t geese_raw)" 1
  loop "$(t geese_raw)" 0.5 "$(t geese)"
  level "$(t geese)" I -20 "$(t geese_l)"
  push "$(t geese_l)" 5 "$(t geese_p)" loop
  finish "$(t geese_p)" I -15 sfx/geese
fi

# One big gust swelling up out of a snowy wind recording and dying away.
if want sfx/gust; then
  clip "$SNOW_WIND" 16.25 20.75 "$(t gust)" 1 1.0 1.5
  finish "$(t gust)" M -16 sfx/gust
fi

# A near miss: the second half of a whoosh-by, building to the pass.
if want sfx/whoosh; then
  clip "$WHOOSH" 1.5 3.2 "$(t whoosh)" 1 0.3 0.4
  finish "$(t whoosh)" M -15 sfx/whoosh
fi

# Collision: a cartoon slapstick bonk.
if want sfx/hit; then
  clip "$BONK" 0.05 0.65 "$(t hit)" 2 0.002 0.15
  finish "$(t hit)" M -14 sfx/hit
fi

# Bouncing off a roof: one goofy spring boing.
if want sfx/bounce; then
  clip "$BOING" 2.74 4.30 "$(t bounce)" 2 0.003 0.3
  finish "$(t bounce)" M -15 sfx/bounce
fi

# Bonk into a house wall: a wooden thud, then snow sliding off.
if want sfx/crash; then
  clip "$FENCE_THUD" 0.0 0.45 "$(t crash_a0)" 2 0.002 0.1
  level "$(t crash_a0)" M -20 "$(t crash_a)"
  clip "$SNOW_SLIDE" 3.80 4.45 "$(t crash_b0)" 2 0.01 0.2
  level "$(t crash_b0)" M -20 "$(t crash_b)"
  mix "$(t crash)" "$(t crash_a)@0@0" "$(t crash_b)@0.12@-2"
  finish "$(t crash)" M -14 sfx/crash
fi

# Through the treetops: branches crushing, then snow falling off them.
if want sfx/treetops; then
  clip "$BRANCHES" 0.05 0.80 "$(t tree_a0)" 2 0.005 0.1
  level "$(t tree_a0)" M -20 "$(t tree_a)"
  clip "$SNOW_SLIDE" 2.70 3.35 "$(t tree_b0)" 2 0.01 0.2
  level "$(t tree_b0)" M -20 "$(t tree_b)"
  mix "$(t treetops)" "$(t tree_a)@0@0" "$(t tree_b)@0.45@-4"
  finish "$(t treetops)" M -15 sfx/treetops
fi

# A delivery drone: a big six-rotor DJI S900 at full revs. The steadiest
# stretch, where its 244 and 730 Hz notes hold.
if want sfx/drone; then
  clip "$S900" 38.50 46.75 "$(t drone_raw)" 1
  loop "$(t drone_raw)" 0.5 "$(t drone)"
  finish "$(t drone)" I -17 sfx/drone
fi

# The same drone shutting down, then its box landing in the snow.
if want sfx/drone_down; then
  clip "$S900" 47.20 48.80 "$(t dd_a0)" 1 0.01 0.35
  level "$(t dd_a0)" M -20 "$(t dd_a)"
  clip "$BOX" 0.0 0.62 "$(t dd_b0)" 1 0.003 0.2
  level "$(t dd_b0)" M -20 "$(t dd_b)"
  clip "$SNOW_STOMP" 2.78 3.25 "$(t dd_c0)" 1 0.003 0.1
  level "$(t dd_c0)" M -20 "$(t dd_c)"
  mix "$(t drone_down)" "$(t dd_a)@0@0" "$(t dd_b)@1.25@-3" "$(t dd_c)@1.27@-5"
  finish "$(t drone_down)" M -15 sfx/drone_down
fi

# Getting low over the trees: pine branches whipping past the runners. The
# recording runs over full scale, so it comes down first.
if want sfx/trees; then
  clip "$PINE" 0.21 0.85 "$(t pine)" 1 0.005 0.06
  mix "$(t trees)" "$(t pine)@0@-6"
  finish "$(t trees)" M -23 sfx/trees
fi

# Landing on a snowy roof: a crunch, the runners sliding, the bells shaking.
if want sfx/land; then
  clip "$SNOW_STOMP" 2.78 3.25 "$(t land_a0)" 2 0.003 0.1
  level "$(t land_a0)" M -20 "$(t land_a)"
  clip "$SNOW_SLIDE" 1.10 1.60 "$(t land_b0)" 2 0.01 0.15
  level "$(t land_b0)" M -20 "$(t land_b)"
  clip "$SLEIGH_HIT" 0.0 0.85 "$(t land_c0)" 2 0.002 0.2
  level "$(t land_c0)" M -20 "$(t land_c)"
  mix "$(t land)" "$(t land_a)@0@0" "$(t land_b)@0.05@-6" "$(t land_c)@0.02@-4"
  finish "$(t land)" M -17 sfx/land
fi

# Taking off: a whoosh rising, with the bells shaking hard.
if want sfx/takeoff; then
  clip "$WHOOSH" 0.3 2.6 "$(t to_a0)" 2 0.2 0.3
  level "$(t to_a0)" M -20 "$(t to_a)"
  clip "$SLEIGH_SHAKE" 9.0 10.8 "$(t to_b0)" 2 0.1 0.5
  level "$(t to_b0)" M -20 "$(t to_b)"
  mix "$(t takeoff)" "$(t to_a)@0@0" "$(t to_b)@0.3@-3"
  finish "$(t takeoff)" M -17 sfx/takeoff
fi

# The hour: one stroke of a big bronze church bell, faded over its hum.
if want sfx/church; then
  clip "$CHURCH" 0.0 7.0 "$(t church)" 2 0.002 3.0
  finish "$(t church)" M -20 sfx/church
fi

# Santa's texting (and a practice lesson popping up): one short buzz of a
# phone vibrating on a wooden table, nothing else.
if want sfx/text; then
  clip "$VIBRATE" 3.76 4.16 "$(t text)" 1 0.005 0.05
  finish "$(t text)" M -24 sfx/text
fi

# Reached the yard: two glockenspiel notes, C then E.
if want sfx/yard; then
  clip "$GLOCK_C" 0.0 1.6 "$(t yard_a0)" 2 0.002 0.6
  level "$(t yard_a0)" M -20 "$(t yard_a)"
  clip "$GLOCK_E" 0.0 1.6 "$(t yard_b0)" 2 0.002 0.6
  level "$(t yard_b0)" M -20 "$(t yard_b)"
  mix "$(t yard)" "$(t yard_a)@0@0" "$(t yard_b)@0.15@0"
  finish "$(t yard)" M -18 sfx/yard
fi

# The Christmas Eve star (fly through it to stop the clock): small chimes
# sparkling steadily, 2.5 s loop (0.3 s crossfade) from the densest stretch.
if want sfx/star; then
  clip "$CHIMES" 19.0 21.8 "$(t star_raw)" 1
  loop "$(t star_raw)" 0.3 "$(t star_l)"
  # All sharp peaks, so it takes the limiter to sit louder.
  push "$(t star_l)" 5 "$(t star)" loop
  finish "$(t star)" I -21 sfx/star
fi

# Caught the star: one upward stroke of a bell tree from silence, rising to
# the top bells, faded as it rings.
if want sfx/star_get; then
  clip "$BELL_TREE" 68.15 69.25 "$(t star_get)" 1 0.005 0.4
  finish "$(t star_get)" M -18 sfx/star_get
fi

# =============================================================== house

# A quiet house at night: a ticking clock over a still room tone. The loop is
# exactly 20 ticks (tick-tock pairs keep their order), cut in the silence
# just before a tick.
if want amb/room; then
  clip "$CLOCK" 0.20 5.53 "$(t clock_raw)" 2 0.002 0.002
  loop "$(t clock_raw)" 0.02 "$(t clock_l)"
  level "$(t clock_l)" I -20 "$(t clock)"
  clip "$ROOMTONE" 4.0 9.81 "$(t rt_raw)" 2
  loop "$(t rt_raw)" 0.5 "$(t rt_l)"
  level "$(t rt_l)" I -20 "$(t rt)"
  mix "$(t room)" "$(t clock)@0@0" "$(t rt)@0@-10"
  finish "$(t room)" I -32 amb/room
fi

# Down the chimney: a scraping slide, a little soot and rubble, a soft thump.
if want sfx/down; then
  clip "$DRAG" 0.55 1.95 "$(t down_a0)" 2 0.15 0.15
  level "$(t down_a0)" M -20 "$(t down_a)"
  clip "$DEBRIS" 0.0 0.66 "$(t down_b0)" 2 0.002 0.15
  level "$(t down_b0)" M -20 "$(t down_b)"
  clip "$SOFT_THUD" 0.0 0.55 "$(t down_c0)" 2 0.002 0.15
  level "$(t down_c0)" M -20 "$(t down_c)"
  mix "$(t down)" "$(t down_a)@0@0" "$(t down_b)@1.2@-6" "$(t down_c)@1.4@0"
  finish "$(t down)" M -17 sfx/down
fi

# Back up the chimney: a longer scrape building up, a trickle of soot.
if want sfx/up; then
  clip "$DRAG" 2.5 4.0 "$(t up_a0)" 2 0.3 0.4
  level "$(t up_a0)" M -20 "$(t up_a)"
  clip "$DEBRIS" 0.0 0.66 "$(t up_b0)" 2 0.002 0.15
  level "$(t up_b0)" M -20 "$(t up_b)"
  mix "$(t up)" "$(t up_a)@0@0" "$(t up_b)@0.6@-10"
  finish "$(t up)" M -18 sfx/up
fi

# The fireplace: a small wood fire crackling steadily, 12 s loop (a
# different stretch of the same fire as the chimney beacon). The one EQ'd
# sound: the take is nearly all low thump, so the engine's behind-you
# lowpass (900 Hz) changed nothing. A +12 dB high shelf at 1.5 kHz brings the
# crackle forward so it audibly dulls when the fire is behind you. The
# boosted pops would hit the peak ceiling well under -26 LUFS, so a fast
# limiter at -3 dBFS catches the few biggest (about 8 of 1300 10 ms windows).
# Fixed +14.5 dB puts it near -26 LUFS before the limiter.
if want sfx/fire; then
  clip "$FIREWOOD" 1.5 14.5 "$(t fire_raw)" 1
  ffmpeg -v error -y -i "$(t fire_raw)" -af "\
highshelf=f=1500:g=12:width_type=q:w=0.7,volume=14.5dB,\
alimiter=limit=0.708:attack=2:release=40:level=false" -c:a pcm_f32le "$(t fire_bright)"
  loop "$(t fire_bright)" 1.0 "$(t fire)"
  finish "$(t fire)" I -26 sfx/fire
fi

# The Christmas tree: a faint electric hum from the lights, an ornament
# tinkle and a soft glass ping, 3.8 s loop.
if want sfx/tree; then
  clip "$HUM" 0.4 2.4 "$(t hum_raw)" 1
  loop "$(t hum_raw)" 0.1 "$(t hum_l)"
  sox "$(t hum_l)" "$(t hum_l)" "$(t hum_2)"
  level "$(t hum_2)" I -20 "$(t hum)"
  clip "$TINKLE" 0.0 0.5 "$(t tink0)" 1 0.002 0.1
  level "$(t tink0)" M -20 "$(t tink)"
  clip "$WINE_GLASS" 2.90 4.40 "$(t glass0)" 1 0.002 0.6
  level "$(t glass0)" M -20 "$(t glass)"
  mix "$(t tree_mix)" "$(t hum)@0@-8" "$(t tink)@0.3@0" "$(t glass)@2.2@-6"
  ffmpeg -v error -y -i "$(t tree_mix)" -af "atrim=0:3.8" -c:a pcm_f32le "$(t tree)"
  finish "$(t tree)" I -24 sfx/tree
fi

# A plate of cookies: a china plate clinks about once a second, 2.2 s loop.
if want sfx/plate; then
  clip "$CHINA" 5.42 5.90 "$(t plate_a0)" 1 0.002 0.1
  level "$(t plate_a0)" M -20 "$(t plate_a)"
  clip "$CHINA" 0.08 0.52 "$(t plate_b0)" 1 0.002 0.1
  level "$(t plate_b0)" M -20 "$(t plate_b)"
  mix "$(t plate_mix)" "$(t plate_a)@0.02@0" "$(t plate_b)@1.2@-3"
  pad "$(t plate_mix)" 2.2 "$(t plate)"
  finish "$(t plate)" I -26 sfx/plate
fi

# A cat purring, 8 s loop.
if want sfx/purr; then
  clip "$PURR" 2.0 10.5 "$(t purr_raw)" 1
  loop "$(t purr_raw)" 0.5 "$(t purr)"
  level "$(t purr)" I -24 "$(t purr_l)"
  push "$(t purr_l)" 5 "$(t purr_p)" loop
  finish "$(t purr_p)" I -19 sfx/purr flac
fi

# Walking straight at the cat: one short, sharp hiss from a real house cat
# (a warning before you step on him).
if want sfx/hiss; then
  clip "$HISS" 0.295 0.965 "$(t hiss)" 1 0.003 0.12
  finish "$(t hiss)" M -15 sfx/hiss
fi

# Stepped on the cat: one sharp yowl.
if want sfx/yowl; then
  clip "$YOWL" 0.03 0.95 "$(t yowl)" 1 0.005 0.15
  finish "$(t yowl)" M -14 sfx/yowl
fi

# The cat gets up to pad somewhere new: one short, soft "mrrp" trill. The
# source is hot; the default mono downmix (-3 dB a side) peaks just over full
# scale, so the two sides are averaged instead.
if want sfx/mrrp; then
  clip "$MRRP" 0.0 0.85 "$(t mrrp_st)" 2 0.005 0.08
  ffmpeg -v error -y -i "$(t mrrp_st)" -af "pan=mono|c0=0.5*c0+0.5*c1" -c:a pcm_f32le "$(t mrrp)"
  level "$(t mrrp)" M -16 "$(t mrrp_l)"
  push "$(t mrrp_l)" 5 "$(t mrrp_p)"
  finish "$(t mrrp_p)" M -11 sfx/mrrp
fi

# A dog growling a warning.
if want sfx/growl; then
  clip "$GROWL" 0.0 1.6 "$(t growl)" 1 0.02 0.3
  finish "$(t growl)" M -15 sfx/growl
fi

# The dog barks: three quick barks from a big dog.
if want sfx/bark; then
  clip "$BARK" 0.15 1.30 "$(t bark)" 1 0.005 0.1
  finish "$(t bark)" M -14 sfx/bark
fi

# Treat: the dog snaps the treat up, then crunches it.
if want sfx/treat; then
  clip "$DOG_GRAB" 0.10 0.36 "$(t treat_a0)" 1 0.005 0.05
  level "$(t treat_a0)" M -20 "$(t treat_a)"
  clip "$DOG_CHEW" 7.0 9.0 "$(t treat_b0)" 1 0.01 0.25
  level "$(t treat_b0)" M -20 "$(t treat_b)"
  mix "$(t treat)" "$(t treat_a)@0@0" "$(t treat_b)@0.3@0"
  finish "$(t treat)" M -18 sfx/treat
fi

# Someone coming slowly down wooden stairs (80 steps a minute), with floor
# boards creaking. The loop is exactly 8 steps.
if want sfx/stairs; then
  clip "$STAIRS" 0.10 6.14 "$(t stairs_raw)" 1 0.002 0.002
  loop "$(t stairs_raw)" 0.03 "$(t stairs_l)"
  level "$(t stairs_l)" I -20 "$(t steps)"
  clip "$CREAK" 0.45 1.30 "$(t creak_a0)" 1 0.02 0.2
  level "$(t creak_a0)" M -20 "$(t creak_a)"
  clip "$CREAK" 6.00 7.30 "$(t creak_b0)" 1 0.02 0.3
  level "$(t creak_b0)" M -20 "$(t creak_b)"
  mix "$(t stairs_mix)" "$(t steps)@0@0" "$(t creak_a)@0.85@-4" "$(t creak_b)@3.85@-4"
  ffmpeg -v error -y -i "$(t stairs_mix)" -af "atrim=0:6.01" -c:a pcm_f32le "$(t stairs)"
  level "$(t stairs)" M -16 "$(t stairs_l)"
  push "$(t stairs_l)" 5 "$(t stairs_p)" loop
  finish "$(t stairs_p)" M -11 sfx/stairs
fi

# A sleepy child at the top of the stairs: "Mom?" (ElevenLabs sound
# generation; see tools/sounds.md).
if want sfx/kid; then
  clip "$KID" 0.0 1.45 "$(t kid)" 1 0.01 0.25
  finish "$(t kid)" M -16 sfx/kid
fi

# Leaving the present: paper rustle, the box set down on carpet, a quick
# shimmer of a bell tree.
if want sfx/present; then
  clip "$PAPER" 1.45 1.98 "$(t pres_a0)" 1 0.01 0.1
  level "$(t pres_a0)" M -20 "$(t pres_a)"
  clip "$BOX" 0.0 0.62 "$(t pres_b0)" 1 0.002 0.1
  level "$(t pres_b0)" M -20 "$(t pres_b)"
  clip "$BELL_TREE" 21.9 23.4 "$(t pres_c0)" 1 0.01 0.5
  level "$(t pres_c0)" M -20 "$(t pres_c)"
  mix "$(t present)" "$(t pres_a)@0@-2" "$(t pres_b)@0.35@0" "$(t pres_c)@0.55@-4"
  finish "$(t present)" M -17 sfx/present
fi

# Setting presents down under the tree (held key): one real take of hands
# digging through a fabric bag with wrapped things inside rustling, 3.5 s
# loop (0.2 s crossfade). Starts on a paper rustle, then steady rummaging.
if want sfx/wrap; then
  clip "$RUMMAGE" 2.5 6.2 "$(t wrap_raw)" 1 0.005 0.005
  loop "$(t wrap_raw)" 0.2 "$(t wrap)"
  finish "$(t wrap)" I -26 sfx/wrap
fi

# Eating a cookie: one crunchy bite and two chews.
if want sfx/munch; then
  clip "$COOKIE" 2.40 4.05 "$(t munch)" 2 0.005 0.15
  finish "$(t munch)" M -17 sfx/munch
fi

# One soft footstep on carpet (sneakers).
if want sfx/step; then
  clip "$CARPET" 1.40 1.75 "$(t step)" 1 0.002 0.1
  finish "$(t step)" M -26 sfx/step
fi

# Bumping into a wall or a chair: a soft, distant thud.
if want sfx/wall; then
  clip "$SOFT_THUD" 0.0 0.5 "$(t wall)" 2 0.002 0.15
  finish "$(t wall)" M -20 sfx/wall
fi
