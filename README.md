# FreescapeBlood

Castle Master (Incentive Software, 1990) in the [Blood](https://github.com/anomalyco/blood) language: a port of
[FreescapeBevy](https://github.com/kblood/FreescapeBevy) (Rust + Bevy) that plays the original DOS game's files.
Windows and Direct3D 11.

The game's files are not included. You need `CMEDF`, `CMLE`, `CME.EXE` and `CME.DAT` from the English EGA version.

## Play
```
. tools/env.sh
"$BLOOD" build --release -o target/freescape.exe
target/freescape.exe DATA_DIR
```
On this PC `play.cmd` does it with the data in `..\CastMa`. W A S D: go, mouse: look (click to capture, Esc to
release), left button: shoot, F: use, C: crawl, Shift: walk or run, R: play again when the game has ended. `--help` lists the options.

## Checks
| Command (Git Bash) | What it does |
|---|---|
| `"$BLOOD" check`, `test`, `lint` | types, unit tests, style |
| `tools/parity.sh` | runs port and original on the same game files and compares every line: data, geometry, pictures, random play through all areas and four games from start to victory |
| `"$BLOOD" build --release freescape.tools.audit.main -o target/audit.exe` | headless checks of the game's data, and of every program and entrance in play; `target/audit.exe DATA_DIR` |
| `target/freescape.exe DATA_DIR --hidden --no-intro --area 2:54 --frames 60 --shot x.bmp` | a picture without a window |

`parity.sh` needs Rust and a clone of FreescapeBevy in the folder beside this one. It compares with the commit named in
the script (`BEVY`); after a change of the rules there, port it and move the commit.

## Layout
`src/data` file formats, `src/rules` the complete rules of the original, `src/engine` geometry, camera, messages and
the clock that drives the rules, `src/app` the program and the flat picture on top, `src/host` + `native` window,
Direct3D and sound in C, `src/tools` the checking programs. [docs/PORTING.md](docs/PORTING.md) maps the Rust code to the
Blood code and lists where the port differs. Status: [GOAL.md](GOAL.md).
