# Zone of Control for Crusader Kings III

EU4-style forts: an army cannot be ordered past an enemy fort. Routes go around the zone or are
refused, for the player and the AI alike.

CK3 script cannot touch pathfinding, so this is a native DLL (Rust) plus a small companion mod.
It supports **CK3 1.21.2 only**. On any other version it recognises that the game has changed,
writes "not active" to `logs/zone_of_control.log` and leaves the game alone.

## Rules
- A holding with fort level 5 or more controls its own barony and every land barony next to it.
- Entering an enemy zone from outside makes the barony you came from the *return province*.
- Inside, an army may go to an enemy fort, back to the return province, or to a barony with at
  most one uncontrolled land barony between it and the return province.
- An occupied fort works for its occupier. A barony with a friendly fort in it is not controlled.
- The sea is never controlled. Raiding and retreating armies are not stopped.
- An army past the point where the game lets it turn back finishes that step, even if a fort
  changes hands meanwhile.
- An army is never locked in: if no legal step is left, its position becomes the return province.

The EU4 rules follow the EU4 wiki. The sea, raider, retreat and lock-in rules are choices made
for CK3.

## Map mode
The round tower button above the map mode buttons opens the "Zone of Control" map mode.

- Blue: your realm and your side in a war. Dark is a fort, light the land it controls.
- Red: your enemies, in the same way. Blue with red stripes is controlled by both sides.
- Yellow: land in your realm that no fort controls.
- Brown: everybody else. Slate grey: controlled by nobody.

"Enemy" means at war with you now. The map follows sieges, wars and new fort levels as they happen.
In debug mode the game's own construction map mode is not affected.

## Install
Build, close the game, run the installer, then add "Zone of Control" to the playset.

    cargo build --release --workspace
    powershell -ExecutionPolicy Bypass -File install.ps1            # -Remove uninstalls
    # -Game "<path>" if the game is not in Steam's default folder

The DLL goes into the game's `binaries` folder as `winhttp.dll` and does nothing unless the mod
is enabled. Settings: `mod/zone_of_control/zone_of_control.ini` in the CK3 documents folder.

Existing saves work, and saves stay loadable without the mod. Return provinces are kept in
`zone_of_control_returns.bin` next to the saves; without it they are estimated.
Multiplayer is untested: every player would need the same DLL, mod and settings.

## Code
- `src/rules.rs`: the rules and the route search, with unit tests (`cargo test --lib`)
- `src/lib.rs`: the hooks and the return-province journal
- `src/map.rs`: the colours of the map mode; its name, button and legend are files in `mod/`
- `src/game.rs`: addresses, structure offsets and signatures for 1.21.2
- `src/proxy.rs`, `build.rs`: pass winhttp.dll calls on to the real one
- `src/hook.rs`: function hooking
- `re/ckre.py`: static-analysis helper used to find the addresses

## Testing in the game
Uninstall first, or the installed DLL loads as well.

    ./run-test.sh <name> <enforce 0|1> [-continuelastsave]

runs a world without a window, in its own user folder `testdata/<name>`; counters are in its
`logs/zone_of_control.log`. With enforcement on, `violations` must stay 0.
Steps the rules exempt are counted apart: `locked` (past the turning point), `retreat_ends`,
`forced` (the game moved the army itself).
`cargo build --release --features selftest --target-dir target/selftest` makes a build in which
armies keep trying forbidden orders; run it with `ZOC_DLL=<that dll>` and look for `ILLEGAL 0`.

`cargo build --release --features maptest --target-dir target/maptest` makes a build that opens the
map mode by itself 15 seconds after a save has loaded and logs what it counted.

## After a game patch
Every address in `src/game.rs` has to be found again and its signature updated, and the
structure offsets checked, then the tests above repeated.
