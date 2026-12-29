# FreescapeBlood

Port of FreescapeBevy (Rust + Bevy) to the Blood language (anomalyco/blood, v0.0.25, pre-alpha).
Rule: 1:1 port of behaviour first; change design only where Blood makes something smarter.
Reference implementation: `C:\Modding\CastleMaster\FreescapeBevy` (crates/freescape-data, crates/freescape-engine).
Game data (CMEDF, CML*, CME.EXE) lives in `C:\Modding\CastleMaster\CastMa`, never in git.

## Milestones
1. [x] Texts, EXEPACK unpacker, DOS database, objects, connections, apertures, ghosts.
2. [x] FCL bytecode and virtual machine.
3. [x] Geometry, CPU renderer, collision, aiming, arrival.
4. [x] The rules of the game: player, streams, groups, sensors, castle rules, messages.
5. [x] Window with Direct3D 11, HUD, sky, sound, game loop.
6. [x] Verified: `tools/parity.sh` compares 143917 lines, 27852 VM runs, 416 pictures and 61800 steps of random
   play with the Rust original, bit for bit.
7. [ ] See-through portals (also open in FreescapeBevy).
8. [ ] The bot of FreescapeBevy is not ported.

Not covered by the comparison: the Direct3D picture, the HUD and the camera (looked at in screenshots), and the
sound as it is played (the samples were compared as WAV files).

## Found in FreescapeBevy
Fixed in both on 2026-12-29:
1. Ghost groups imported from area 255 are never stepped, so ghosts do not move.
2. Crawling raises the eye: `EYE_CRAWL` 2.0 is above the standing 1.5 or 1.75.
3. A restart keeps group animations and colour remaps of areas already visited.
4. FCL cannot change objects in areas that have not been loaded yet.
5. The crush check after a GOTO tests the old area's boxes at the new position.
6. Near and far faces of cubes are wound the other way round.

Kept as they are:
- The mouse of area 101 starts only while a sensor there is alive, as `sensor_tick` returns before it otherwise.
- A key id outside 1..32 still counts as a collected key.
- A wall whose second dither colour is black is drawn in one colour; only the ground dithers with black.

## Blood notes (learned here)
- `let` is mutable. `let mut` is a syntax error.
- Test titles are sentences; `?` inside a test fails the test, `fails {}` is not allowed on a test.
- `"GLOBAL"` is already `str`; `.to_str()` / `.to_owned()` do not exist on it. Use `.clone()` on owned `str`.
- `Bytes.to_str()` fails `std.Malformed`; function signatures must name it in `fails { ... }`.
- A program needs an entry `<namespace>.main`; other names get no arguments or files.
- `priv` functions of the same name in two files of one namespace clash.
- A `mut` method changes the variable it is called on: `p.f()` is enough.
- `i32` has no `min`/`max`; use `if`.
- A catch-all arm over several error types can only ignore or raise; name the types to read them.
- Rust's `to_degrees` is one bit from `x * (180.0 / PI)`.
- Two Blood commands on one source at a time can fail with "source was superseded".

## Session log
- Session 1: scaffold (`package.blood`), milestone 1 ported. `blood test` 3/3, `blood check` ok, `blood lint` 0 findings.
- Session 2 (2026-12-29): data, VM, geometry and collision ported with the parity test; then nine lanes in parallel
  for the rest, joined by the game loop and the random-play comparison. 108 tests, lint 0 findings.
- Session 3 (2026-12-29): the six bugs are fixed in FreescapeBevy too, and the comparison runs without exceptions.
