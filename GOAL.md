# FreescapeBlood

Port of FreescapeBevy (Rust + Bevy) to the Blood language (anomalyco/blood, v0.0.25, pre-alpha).
Rule: 1:1 port of behaviour first; change design only where Blood makes something smarter.
Reference implementation: `C:\Modding\CastleMaster\FreescapeBevy` (crates/freescape-data, crates/freescape-engine).
Game data (CMEDF, CML*, CME.EXE) lives in `C:\Modding\CastleMaster\CastMa`, never in git.

## Milestones
1. [x] Texts, EXEPACK unpacker, DOS database, objects, connections, apertures, ghosts.
2. [x] FCL bytecode.
3. [x] Geometry and CPU renderer.
4. [x] The complete rules of the original (`src/rules`): scripts, movement on cells, aiming, groups, ghosts, clock,
   endings; and the adapter that plays them (`src/engine/play.blood`, `player.blood`, `messages.blood`).
5. [x] Window with Direct3D 11, HUD, sky, sound, game loop.
6. [x] Verified: `tools/parity.sh` compares with FreescapeBevy `554b83d`, bit for bit: 84182 lines of data and
   geometry, 416 pictures, 123600 frames of random play, 46659 acts on the rules alone, and four saved routes from
   the start of the game to victory.
7. [ ] See-through portals, which FreescapeBevy has (`portals.rs`).

Not covered by the comparison: the Direct3D picture and the HUD (looked at in screenshots), the shaking of the view
in haunted areas, and the sound as it is played (the samples were compared as WAV files). Random play of the whole
game never runs out of time; that ending is only reached on the rules alone.

## Found in FreescapeBevy
Fixed in both on 2026-12-29:
1. Ghost groups imported from area 255 are never stepped, so ghosts do not move.
2. Crawling raises the eye: `EYE_CRAWL` 2.0 is above the standing 1.5 or 1.75.
3. A restart keeps group animations and colour remaps of areas already visited.
4. FCL cannot change objects in areas that have not been loaded yet.
5. The crush check after a GOTO tests the old area's boxes at the new position.
6. Near and far faces of cubes are wound the other way round.

Kept as it is:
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
- `match` and `is` cannot change what they look at; keep a value that changes beside the enum, not inside it.
- `sin` and `cos` of `f32` round to the nearest number; Rust on Windows is off by a bit for one value in a thousand.
- Rust's `to_degrees` is one bit from `x * (180.0 / PI)`.
- Two Blood commands on one source at a time can fail with "source was superseded".

## Session log
- Session 1: scaffold (`package.blood`), milestone 1 ported. `blood test` 3/3, `blood check` ok, `blood lint` 0 findings.
- Session 2 (2026-12-29): data, VM, geometry and collision ported with the parity test; then nine lanes in parallel
  for the rest, joined by the game loop and the random-play comparison. 108 tests, lint 0 findings.
- Session 3 (2026-12-29): the six bugs are fixed in FreescapeBevy too, and the comparison runs without exceptions.
- Session 4 (2026-12-31): the shared rules of FreescapeBevy replace the port's own virtual machine, collision, groups and
  castle rules. New to the player: walking and running, movement on the original's cells, messages that wait for each
  other, all five endings. The comparison follows `554b83d`. 76 tests (those of the removed code went with it), lint 0
  findings, audit 0 failed.
