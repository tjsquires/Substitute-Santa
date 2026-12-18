# Substitute Santa

Santa and Mrs. Claus are in the Bahamas, and you're the temp. Fly the sleigh from roof to roof, slide down the chimney, leave the presents under the tree and get back out before anybody wakes up. Watch out for planes, very angry geese, a rival company's delivery drones, dogs, cats and light sleepers.

There's a five-minute timed Christmas Eve, an Endless mode, and Santa's own sleigh simulator if you want a practice run first. Press F1 anywhere in the game for help.

Made with [Hearken](https://github.com/orinks-games/hearken).

## Playing

Grab the latest build for Windows, Mac or Linux from [Releases](https://github.com/tjsquires/Substitute-Santa/releases). Released copies update themselves.

Headphones are best. Positioned sounds play in 3D through [OpenAL Soft](https://openal-soft.org/), which ships with the Windows and Mac builds. On Linux, install your distro's OpenAL Soft package (`libopenal1` on Debian and Ubuntu).

## Building from source

```sh
cargo install --git https://github.com/orinks-games/hearken hearken-cli
hearken play --source
```

The sounds are in the repo as one encrypted file, `sounds.enc`. Most of them are licensed recordings that may only ship sealed inside a release, so without the key a build from source plays the game's built-in placeholder sounds instead. `tools/sounds.md` lists where every sound came from.

## License

The code and text are under the [PolyForm Noncommercial License 1.0.0](LICENSE.md): use them, change them and share them for anything that isn't making money, and keep the `Required Notice:` line that credits me. The sounds keep their own licenses (see `tools/sounds.md`), and Hearken has its own.
