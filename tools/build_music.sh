#!/usr/bin/env bash
# Builds sounds/music/*.ogg from the public-domain recordings in sounds_raw/music.
# Re-runnable: ./tools/build_music.sh   (needs ffmpeg and sox)
# Sources and licenses: tools/music.md. The game does not play music keys yet.
#
# Plain cuts only: trim, fade, one linear gain to a loudness target, Ogg Vorbis q5.
# (This ffmpeg has no libvorbis, so sox does the Ogg encode.)
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
RAW="$ROOT/sounds_raw/music"
OUT="$ROOT/sounds/music"
TMP="$(mktemp -d)"
trap 'rm -rf "$TMP"' EXIT
mkdir -p "$OUT"

# Integrated loudness (LUFS) of a file.
lufs() {
  ffmpeg -nostats -hide_banner -i "$1" -af ebur128 -f null - 2>&1 |
    awk '/Integrated loudness/{f=1} f && /I:/{print $2; exit}'
}

# finish <in.wav> <target LUFS> <out.ogg>: one gain to the target, then encode.
finish() {
  local now gain
  now="$(lufs "$1")"
  gain="$(awk -v t="$2" -v n="$now" 'BEGIN{printf "%.2f", t-n}')"
  sox "$1" -C 5 "$3" gain "$gain"
  echo "$(basename "$3"): was $now LUFS, gain $gain dB -> $(lufs "$3") LUFS, $(soxi -D "$3") s"
}

# Title: Jingle Bells, Starlifter and Roots in Blue (USAF Band of Mid-America).
# Upbeat instrumental (guitar/bluegrass). The whole tune, 0-119 s, with the
# recording's own fade-out; 20 ms fade-in to avoid a click.
ffmpeg -v error -y -i "$RAW/usaf_jingle_bells_starlifter.mp3" \
  -af "atrim=0:119.0,asetpts=N/SR/TB,afade=t=in:d=0.02,afade=t=out:st=117.5:d=1.5" \
  -ar 44100 -c:a pcm_f32le "$TMP/title.wav"
finish "$TMP/title.wav" -23 "$OUT/title.ogg"

# Results: "Silent Nights", USAF Band of the Rockies concert band.
# The soft opening statement only, 0.9-48.2 s, ending on the breath before the
# full band comes in at 48.3 s; fade over the phrase's own decay (46.0-48.2).
ffmpeg -v error -y -i "$RAW/usaf_silent_nights_rockies.mp3" \
  -af "atrim=0.9:48.2,asetpts=N/SR/TB,afade=t=in:d=0.3,afade=t=out:st=45.1:d=2.2" \
  -ar 44100 -c:a pcm_f32le "$TMP/results.wav"
finish "$TMP/results.wav" -23 "$OUT/results.ogg"

# Flight: Away in a Manger, Starlifter and Roots in Blue (USAF Band of
# Mid-America), acoustic instrumental. Loop: one 41.49 s cycle of the tune,
# 9.620-51.111 s; the two ends were matched by cross-correlation (the same bars
# a verse apart). The first 1 s is an equal-power crossfade from the bar just
# after the end (51.111-52.111 s) into the start, so the end runs straight on.
S=9.620; E=51.111; XF=1.0
ffmpeg -v error -y -i "$RAW/usaf_away_in_a_manger_starlifter.mp3" \
  -filter_complex "\
[0:a]aresample=44100,asplit=2[a][b];\
[a]atrim=$S:$E,asetpts=N/SR/TB,afade=t=in:d=$XF:curve=qsin[body];\
[b]atrim=$E:$(awk -v e=$E -v x=$XF 'BEGIN{print e+x}'),asetpts=N/SR/TB,afade=t=out:d=$XF:curve=qsin[tail];\
[body][tail]amix=inputs=2:duration=first:normalize=0[out]" \
  -map "[out]" -c:a pcm_f32le "$TMP/flight.wav"
finish "$TMP/flight.wav" -28 "$OUT/flight.ogg"

# Alternate flight bed (not used by default): Silent Night on a Polyphon music
# box disc (c. 1880), mono. Weaker license evidence than the USAF tracks (see
# tools/music.md), and its tines sit where the game's chimes are.
# Loop: the whole tune from its first note (1.10 s) to the end of the disc
# (57.2 s). The last 1.5 s (the final chord dying away) is laid over the start,
# the way the tune would ring on if the box played again, then cut off, so the
# end of the file runs straight into the start with no gap or click.
ffmpeg -v error -y -i "$RAW/polyphon_stille_nacht.ogg" \
  -filter_complex "\
[0:a]aresample=44100,asplit=2[a][b];\
[a]atrim=1.10:55.70,asetpts=N/SR/TB,afade=t=in:d=0.01[body];\
[b]atrim=55.70:57.20,asetpts=N/SR/TB,afade=t=out:st=1.0:d=0.5[tail];\
[body][tail]amix=inputs=2:duration=first:normalize=0[out]" \
  -map "[out]" -c:a pcm_f32le "$TMP/musicbox.wav"
finish "$TMP/musicbox.wav" -28 "$OUT/flight_musicbox.ogg"
