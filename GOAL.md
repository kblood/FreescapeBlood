# FreescapeBlood

Port of FreescapeBevy (Rust + Bevy) to the Blood language (anomalyco/blood, v0.0.25, pre-alpha).
Rule: 1:1 port of behaviour first; change design only where Blood makes something smarter.
Reference implementation: `C:\Modding\CastleMaster\FreescapeBevy` (crates/freescape-data, crates/freescape-engine).
Game data (CMEDF, CML*, CME.EXE) lives in `C:\Modding\CastleMaster\CastMa`, never in git.

## Milestones
1. [x] `freescape.data.lang` — port of `lang.rs` (read_lang_strings, resolve_area_name), 3 tests pass.
2. [ ] `unpack` — port of `unpack.rs` (EXEPACK unpacker); compare output bytes with Rust `unpack_exe` on CME.EXE.
3. [ ] `dos_db` / `objects` / `connections` / `apertures` / `ghosts` — DOS database and object parsing; golden against `export_new/*.json`.
4. [ ] `fcl` + `fcl_vm` — FCL bytecode and VM.
5. [ ] Renderer: Blood host with D3D11 via FFI (pattern: `OpenCityBlood/native/oc_host.c`, `docs/BLOOD.md`).
6. [ ] Player, collision (solidBox parity with the Rust collider), portals.

## Blood notes (learned here)
- `let` is mutable. `let mut` is a syntax error.
- Test titles are sentences; `?` inside a test fails the test, `fails {}` is not allowed on a test.
- `"GLOBAL"` is already `str`; `.to_str()` / `.to_owned()` do not exist on it. Use `.clone()` on owned `str`.
- `Bytes.to_str()` fails `std.Malformed`; function signatures must name it in `fails { ... }`.

## Session log
- Session 1: scaffold (`package.blood`), milestone 1 ported. `blood test` 3/3, `blood check` ok, `blood lint` 0 findings.
