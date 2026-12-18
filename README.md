# Substitute Santa

Santa and Mrs. Claus are in the Bahamas, and you're the temp. Fly the sleigh from roof to roof, slide down the chimney, leave the presents under the tree and get back out before anybody wakes up. Watch out for planes, very angry geese, a rival company's delivery drones, dogs, cats and light sleepers.

There's a five-minute timed Christmas Eve, an Endless mode, and Santa's own sleigh simulator if you want a practice run first. Press F1 anywhere in the game for help.

Made with [Hearken](https://github.com/orinks-games/hearken).

## Playing

Grab the latest build for Windows, Mac or Linux from [Releases](https://github.com/tjsquires/Substitute-Santa/releases). Released copies update themselves.

Headphones are best. Positioned sounds play in 3D through [OpenAL Soft](https://openal-soft.org/), which ships with the Windows and Mac builds. On Linux, install your distro's OpenAL Soft package (`libopenal1` on Debian and Ubuntu).

## System requirements

- **Windows:** Windows 10 or 11, 64-bit.
- **Mac:** a Mac with Apple silicon (M1 or newer), on macOS 11 Big Sur or later. Intel Macs can't run it, sorry.
- **Linux:** 64-bit (x86-64) with glibc 2.39 or newer, so Ubuntu 24.04, Debian 13, Fedora 40 or anything newer. You'll want OpenAL Soft for the 3D sound and Speech Dispatcher for speech.
- **Speech:** whatever screen reader you've got running, like NVDA, JAWS, VoiceOver, or Orca through Speech Dispatcher. With no screen reader on Windows, it uses the built-in Windows voices.
- **Controls:** a keyboard, or a game controller. Xbox and PlayStation pads work, and so do most others.
- **Sound:** headphones, honestly. The whole game is hearing where things are.
- **Space:** about 30 MB.

## Building from source

```sh
cargo install --git https://github.com/orinks-games/hearken hearken-cli
hearken play --source
```

The sounds are in the repo as one encrypted file, `sounds.enc`. Most of them are licensed recordings that may only ship sealed inside a release, so without the key a build from source plays the game's built-in placeholder sounds instead. `tools/sounds.md` lists where every sound came from.

## Credits

Made by TJ Squires.

### Engine

Built on [Hearken](https://github.com/orinks-games/hearken) by Joshua Tubbs (Orinks). It handles the menus, the speech, controllers, updates and a whole pile of other stuff I didn't have to write myself, so thank you.

### Music

All the music is played by United States Air Force bands, which makes it public domain. Thanks, taxpayers.

- Title screen: "Jingle Bells" by Starlifter and Roots in Blue, from the United States Air Force Band of Mid-America, off *The Spirit of the Season* (2020).
- Flying: "Away in a Manger", same band, same album.
- End of the night: "Silent Night" by the Concert Band of the United States Air Force Band of the Rockies, off *Holiday Brass* (2000).

### Sounds

Most of the sounds come from the [Sonniss GDC Game Audio Bundles](https://sonniss.com/gameaudiogdc), 2015 through 2019. The libraries I pulled from are by 3maze, Alexander Fokshtein, Bart Kamski, BlueZone, Coll Anderson, Detunized, Double Trouble Audio, Eiravaein Works, George Karagioules, Giorgio Riolo, InspectorJ, Pole Position, Red Libraries, ShapingWaves, Sound Spark LLC, SoundBits, Soundrangers, The Chris Alan, The Sound Keeper, The Sound Pack Tree and The Soundcatcher.

The rest are from [Freesound](https://freesound.org), all released as CC0, by [Anthousai](https://freesound.org/people/Anthousai/), [bassimat](https://freesound.org/people/bassimat/), [blukotek](https://freesound.org/people/blukotek/), [Bon_Vivant_Pictures](https://freesound.org/people/Bon_Vivant_Pictures/), [HenKonen](https://freesound.org/people/HenKonen/), [hollandm](https://freesound.org/people/hollandm/), [locontrario23](https://freesound.org/people/locontrario23/), [lukabea](https://freesound.org/people/lukabea/), [MBPL](https://freesound.org/people/MBPL/), [megrez7274](https://freesound.org/people/megrez7274/), [metaxis](https://freesound.org/people/metaxis/), [ondrosik](https://freesound.org/people/ondrosik/), [opriema](https://freesound.org/people/opriema/), [se2001](https://freesound.org/people/se2001/), [Selector](https://freesound.org/people/Selector/) and [steffcaffrey](https://freesound.org/people/steffcaffrey/).

The sleepy kid at the top of the stairs was made with [ElevenLabs](https://elevenlabs.io). The beeps and tones, and the drones for now, are made by the game itself.

[tools/sounds.md](tools/sounds.md) and [tools/music.md](tools/music.md) have where every single sound came from, if you're into that sort of thing.

### Software

The 3D sound is [OpenAL Soft](https://openal-soft.org/) by Chris Robinson and its contributors, under the LGPL. Its license comes in the download, and its source is on its website. Speech goes through [Prism](https://github.com/accessware/prismer), and [SDL](https://www.libsdl.org/) does the window, the keyboard and the controllers. Everything else the game is built with, and all their licenses, is listed in `THIRD-PARTY-NOTICES.txt` in the download.

## License

The code and text are under the [PolyForm Noncommercial License 1.0.0](LICENSE.md): use them, change them and share them for anything that isn't making money, and keep the `Required Notice:` line that credits me. The sounds keep their own licenses (see `tools/sounds.md`), and Hearken has its own.
