# From Rust to Blood

How the port maps to [FreescapeBevy](https://github.com/kblood/FreescapeBevy), and what differs. The commit it follows
is `BEVY` in `tools/parity.sh`.

## Mapping
| Rust | Blood |
|---|---|
| `freescape-data` without the rules | `src/data` |
| `freescape-data/src/rules.rs`, `cell_movement.rs` | `src/rules`: `world` (what the database says), `game` (what changes), `cells` (movement), `pick` (aiming), `vm` (scripts) |
| `freescape_data::apply_spfx`, `spfx_lookup` | `src/data/remap.blood` |
| `freescape-engine/src/play.rs` | `src/engine/play.blood` |
| `player_control`, `report`, `place_camera` in `main.rs` | `src/engine/player.blood` |
| `messages.rs`, `resolve_message`, `status_line` | `src/engine/messages.blood` |
| `GameData`, `rules::World`, `AreaData` | `Game`, `Game.world`, `Level` (`src/engine/level.blood`) |
| `Play`, `GameState`, `Player` | `Play` |
| `needs_rebuild` | `p.changed` |
| `portals/surface.rs` | `src/engine/scene.blood` |
| `checks.rs` | `src/tools/audit*.blood` |

The rules decide everything that happens and know no engine. `Play` gives them the player's wishes in steps of one tick
(1/50 s) whatever the frame rate, turns their events into texts, sounds and colours, and copies what is drawn.

The world lies in `Game` and not in `Play`: while `Play` changes, Blood allows no view into it.

## Differences
1. The status line (keys, score, strength, spirits) is shown when the game has ended. The original has the text but
   never shows it.
2. Not ported, as nothing in this port uses them: VR (`activate_ray`, `shoot_ray`, `real_step`, hands), the route
   planner and what only it needs (`route.rs`, `state_key`), portals to look through, the debug keys.
   The saved routes of the planner are played by `tools/parity.sh`.
3. `freescape-data` still has its first virtual machine (`fcl_vm.rs`), which the game no longer uses. The port has
   only the one of the rules.
4. Either Shift key changes between walking and running, not only the left one.

## Comparison
`tools/rust-dump` compiles the original's own functions, cut out of its source by `build.rs`, and replaces only
window, clock and sound. Sines are rounded to the nearest number there, as Blood does it; those of Windows are off by
the last bit for one angle in a thousand.
