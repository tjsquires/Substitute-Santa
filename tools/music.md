# Music

Built by `tools/build_music.sh` from the raw files in `sounds_raw/music/`.
The game doesn't play any `music/...` key yet. These files are ready for when
code starts them (a Music bus, the flight bed looped under the effects).

All three default tracks are recordings by United States Air Force bands. Works
made by US federal employees in their official duties have no copyright
(17 U.S.C. § 105). The Air Force lists these tracks on its own public-domain page,
https://www.music.af.mil/Multimedia/Music/Public-Domain-Music/, and Wikimedia
Commons tags them `{{PD-USGov-Military-Air Force}}`. The tunes themselves are old
public-domain carols, and the arrangers are band members (or none is listed).
No attribution is required. Credit to "United States Air Force Band" is
courteous but optional.

Levels: title and results at -23 LUFS integrated, flight beds at -28 LUFS. Each
is a single linear gain, with no compression or limiting. Ogg Vorbis q5 via sox.

| File | Length | Loop? |
|---|---|---|
| music/title.ogg | 119.0 s | no (has its own ending) |
| music/results.ogg | 47.3 s | no |
| music/flight.ogg | 41.5 s | yes, seamless |
| music/flight_musicbox.ogg | 54.6 s | yes, seamless (alternate, unused) |

## music/title.ogg: Jingle Bells (upbeat)
- Upbeat acoustic/bluegrass instrumental Jingle Bells, guitar-led, the whole tune.
- Source: https://commons.wikimedia.org/wiki/File:Jingle_Bells_(2020)_-_Starlifter_and_Roots_in_Blue_-_United_States_Air_Force_Band_of_Mid-America.mp3
  (raw: `sounds_raw/music/usaf_jingle_bells_starlifter.mp3`, 132.8 s, 48 kHz stereo)
- Performer: Starlifter and Roots in Blue, United States Air Force Band of Mid-America.
  Album *The Spirit of the Season* (2020). Arranged by SSgt Tim Davis and SrA David
  Duneman (USAF), tune by James Pierpont (d. 1893).
- License: public domain. Commons page: Composition `{{PD-USGov-Military-Air Force}}`
  `{{PD-old-auto-expired|deathyear=1893}}`; Mixing/Mastering, Performance and
  Recording `{{PD-USGov-Military-Air Force}}`; source = the Air Force public-domain page.
- Cut: 0–119.0 s (the recording's own fade-out ends at about 118.5 s), 20 ms fade-in, 1.5 s
  fade at the very end. Gain -10.7 dB.
- Instrumental check: speech-to-text on the first 120 s found no words, only "[guitar playing]".

## music/results.ogg: Silent Night (gentle)
- Soft concert-band Silent Night. Only the quiet opening statement, ending before the
  full band comes in.
- Source: https://commons.wikimedia.org/wiki/File:Silent_Nights_-_Concert_Band_-_United_States_Air_Force_Band_of_the_Rockies.mp3
  (raw: `sounds_raw/music/usaf_silent_nights_rockies.mp3`, 162.1 s)
- Performer: Concert Band, United States Air Force Band of the Rockies, *Holiday Brass*
  (2000), Lt Col Philip C. Chevallard. Tune by Franz Xaver Gruber (d. 1863).
- License: public domain. Commons page: Composition `{{PD-old-auto-expired|deathyear=1863}}`;
  Performance and Recording `{{PD-USGov-Military-Air Force}}`; source = the Air Force
  public-domain page. No arranger is listed.
- Cut: 0.9–48.2 s. 0.3 s fade-in, 2.2 s fade-out over the phrase's own decay (the band
  re-enters loud at 48.3 s). Gain -1.9 dB.
- Instrumental check: speech-to-text found no words ("[instrumental music]").

## music/flight.ogg: Away in a Manger (quiet loop)
- Acoustic instrumental Away in a Manger. One verse-long cycle, looped seamlessly, sitting
  low under the flight sounds.
- Source: https://commons.wikimedia.org/wiki/File:Away_in_a_Manger_(2020)_-_Starlifter_and_Roots_in_Blue_-_United_States_Air_Force_Band_of_Mid-America.mp3
  (raw: `sounds_raw/music/usaf_away_in_a_manger_starlifter.mp3`, 130.2 s)
- Performer: Starlifter and Roots in Blue, United States Air Force Band of Mid-America,
  *The Spirit of the Season* (2020). Arranged by SSgt Tim Davis and SrA David Duneman (USAF),
  tune by James R. Murray.
- License: public domain, the same tagging and source as title.ogg.
- Cut: 9.620–51.111 s (41.49 s). The two ends were found by matching chroma and spectrum
  (the same bars, a verse apart), then refined to the sample with cross-correlation.
  The first 1.0 s is an equal-power crossfade from 51.111–52.111 s into the start,
  so the file's end runs straight into its beginning. Gain -16.7 dB to -28 LUFS.
- Instrumental check: speech-to-text on the whole track found no words ("[guitar playing]").

## music/flight_musicbox.ogg: Silent Night on a music box (alternate, not wired)
- A Polyphon music-box disc (about 1880) playing Silent Night. Mono, lo-fi (22 kHz original),
  the whole tune looped.
- Source: https://commons.wikimedia.org/wiki/File:Stille_Nacht.ogg
  (raw: `sounds_raw/music/polyphon_stille_nacht.ogg`, 57.2 s, 22.05 kHz mono)
- License: tagged `{{PD-old}}` on Commons. Source: "Eigene Aufnahme von einer Polyphon
  Lochplatte" (the uploader's own recording of a Polyphon disc); Author: "unbekannt, tot
  seit über 70 Jahren"; Permission: "selbst hochgeladen". **Weaker evidence:** PD-old
  covers the 1880 disc and tune, but the uploader made the recording and released it
  only by tagging the file PD, with no explicit CC0. That's why it's the alternate.
- Cut: 1.10–55.70 s. The last 1.5 s (55.70–57.20 s, the final chord dying away, with a 0.5 s
  fade on its end) is mixed over the start, so the loop wraps with no gap. Gain +4.4 dB.
- Its high tines may also mask the game's chimes (alt tick, yard chime, chimney beacon).

## Considered and left out
- Kevin MacLeod / Audionautix / PeriTune carols: CC BY, need attribution.
- "Deck the Halls (USAFB Concert Band)": the arrangement is credited to Peter Knight, a
  civilian, so it's possibly still under copyright.
- "Fum, Fum, Fum" (USAF Heritage of America): speech-to-text returned full lyrics, so it
  may be sung.
- "JingleBells-Instrumental-.ogg" (Million Dollar Quartet, 1956): the PD claim is doubtful.
- Carol of the Bells (USAF Rockies): unclear whether the band arrangement is based on the
  still-copyrighted Wilhousky setting.
