# Porting in lanes

The port was made by nine lanes in parallel on 2026-12-29; they are done. This file stays for the mapping
between the two code bases and the deliberate differences. The briefs are in `docs/lanes/`.

Reference: `R` = `C:/Modding/CastleMaster/FreescapeBevy/crates/freescape-engine/src/main.rs` (READ ONLY;
never write in FreescapeBevy).
Game data (READ ONLY, never in git): `D` = `C:/Modding/CastleMaster/FreescapeBevy/tests/data`
(CMEDF, CMLE, CME.EXE, CME.DAT).

## Rules
- All lanes work in the SAME folder, `C:/Modding/CastleMaster/FreescapeBlood`, at the same time. Edit ONLY the
  files your lane owns. No git commands that change anything (add, commit, checkout, stash, reset, clean):
  the integrator commits. Keep the signatures in `src/engine/play.blood`, `src/host/host.blood` and the stubs
  you replace: other lanes call them. Need a change there? Say so in your report; do not make it. Other lanes'
  functions may still be stubs: call them as if they worked.
- Port the behaviour exactly, line by line, including order and float arithmetic (f32, same order of
  operations): a test replays random play against the Rust original and compares bit for bit. Better structure
  and speed are welcome where the results stay the same. Behaviour differs only where listed below. Think you
  found another bug in the original? Port it as it is and report it.
- Leave out debug code: println, FREESCAPE_* variables, DIAG, bot, spots, F5/F9.
- Blood is NOT Rust, and you do not know it from training. FIRST read, in
  `$LOCALAPPDATA/Programs/Blood/share/blood/skill/`: `SKILL.md` and `references/traps.md`; grep
  `std.sig` for library functions and `references/errors.md` for error codes. Then read `src/engine/solid.blood`,
  `src/engine/level.blood` and `src/data/fcl_vm.blood` as models of style.
- Every run (Git Bash, in the repo): `tools/lane.sh LANE check`, `... test`, `... lint`, `... build --release ENTRY
  -o target/x.exe`. It builds the last commit plus your own files in `target/lanes/LANE`; that is where `target/x.exe`
  ends up, and where you put your temporary files. Never run Blood on the repo itself. All must be clean for your files.
- Write a few unit tests beside the code, on small made-up data. Test titles are sentences.
- Comments, commits and docs in English, short, only what the code does not say.
- Never show a window, play sound, use loops/nohup in the shell, start other agents, or kill processes you did not start.
- Your last message is the report, at most 25 lines: what is ported, what is not, bugs found in the original,
  what you optimised, results of check/test/lint.

## Blood in short
- `let` is mutable; `let mut` is an error. `mut` at the call: `f(mut x)`; methods `x.f()` need none.
- No `as`: `x.to_u64()`, `.to_f32()`; float to integer truncates and saturates. Overflow traps; `wrapping_mul`.
- No tuple assignment `(a, b) = ..` (`let (a, b) = ..` is fine). No range patterns in `match`: `t if t >= 4 => ..`.
- `if x is .Some(v) {..}`, `let .Some(v) = x else { return }`; the right side of `??` is a plain value.
- `priv` = this file only, yet two files of a namespace cannot have a `priv` of the same name. Without `priv`/`pub`: this namespace.
- Copy an owned field out of a parameter with `.clone()`. While `p` is changed you cannot hold a view into `p`:
  clone the small piece you need first, or index again.
- `for a in 0u64..3`; `for x in list { .. break v } else { v }` is an expression. `"$name ${a.b}"`.
- Struct fields may have defaults. `@derive(Copy)`, `@derive(Copy, Eq)`. Method: `pub fn Play.name(mut p: Play)`.
- Shift counts have the type of the left operand. `v.push_bytes(slice)` for bytes.

## Mapping
| Rust | Blood |
|---|---|
| `GameState` + `Player` | `Play` (`src/engine/play.blood`) |
| `GameData`, `AreaData` | `Game`, `Level` (`src/engine/level.blood`) |
| `gs.fcl` | `p.state` (`FclState`) |
| `obj_states` + `default_states` | `p.world.object(area, id)` / `set_object`; every area is known from the start |
| `render_objects`, `objects` | `l.scenery`, `l.objects` |
| `colliders`, `supports`, `shot_targets`, `ray_targets` | `l.colliders`, `l.supports`, `l.volumes`, `l.targets` |
| `run_stream`, `run_area_and_global`, `apply_goto` | `p.run`, `p.run_conditions`, `p.take_goto` |
| `set_hud`, `resolve_message` | `p.say`, `g.message` |
| `needs_rebuild`, `area_data` | `p.changed`, `g.level(id)` |
| `game_over` / `game_won` | `p.ending` |

## Deliberate differences
1. Ghosts move: the original steps groups from `area_geo`, which lacks the ghosts imported from area 255.
   The port uses `p.level.scenery`, which has them.
2. Crawling lowers the eye: the original's `EYE_CRAWL` 2.0 is above the standing eye. Here the eye is
   `(1.0 if crawling else 2.0) - 0.5 / scale` above the feet, and changing stance moves `pos[1]` by 1.0 at once.
3. A restart is a new `Play`: groups and colour remaps start over too, and all areas are known.
4. After a GOTO the crush check is skipped in that step (the original tests the old area's boxes at the new place).
5. Cube faces are wound the same way all round.
6. The mountain picture comes from CME.EXE itself; the original reads a copy, BG_RAW.bin.
