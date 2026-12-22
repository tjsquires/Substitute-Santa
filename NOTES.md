# Substitute Santa 1.0.1

## Sound
- On some Windows PCs, the game crashed right when it started. It looks like the 3D sound was the culprit, mostly on surround setups and sound cards running at 96 kHz. If your sound setup can't do 3D sound anyway, the game doesn't even try now. It just pans everything left and right, and you'll still hear everything.
- If the game ever does crash while it's starting the 3D sound, it notices the next time you open it, turns the 3D sound off, and tells you. So the worst case is one crash, not a game that never opens.
- There's a new 3D sound setting in Settings, right under the volumes, if you want to turn it off yourself or back on. It kicks in the next time you start the game.
- On Windows, the game only uses its own copy of OpenAL, the thing that does the 3D sound. Before, if that was missing, it'd grab whatever other copy some other program left lying around in Windows.
