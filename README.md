# OP2-KI

*Deutsche Fassung: [README.de.md](README.de.md)*

An AI opponent for **Outpost 2**, written in Rust. It builds a colony, researches, raises armies and attacks like
a fellow player. It runs inside the original game as `op2ki.dll`, loaded by a mission DLL.

This repository holds what is needed to play and watch: the AI, its interface to the game and the missions, plus
[`sim/`](sim/), which runs the AI against itself on op2-sim (the native engine rebuild of op2-rs) without the game.
The training and measuring tools are not part of it. Code comments and in-game messages are in German.

## What's new in v2.1.0

- **Clean end of game:** new DLL export `ki2_ende` and header call `op2ki::ende()`. When the mission DLL is unloaded
  the AI is released and `op2ki.dll` is unloaded too, so it is no longer locked until the game exits. An older
  `op2ki.dll` without the export simply stays loaded.
- **Crash filter fixed** (`op2_crash.hpp`): the mission keeps the previous process-wide crash filter (OPU/Parfait),
  hands crashes on after logging them and restores it when it is unloaded; before, a crash while quitting could jump
  into the unloaded mission DLL and leave Outpost2.exe hanging.
- The missions in [`fertig/`](fertig/) are rebuilt with both changes. Missions built for 1.x/2.0 run with the new
  `op2ki.dll`. Details: [INTEGRATION.md](INTEGRATION.md#end-of-game-and-unloading-void-op2kiende-end).

- **Fewer bridge calls** (ideas from bufke, PRs #6 and #7): `Tick()` and `IsEden(p)` are read once per AI call, and
  the base layout plan reads the tiles of its window once per plan (about 70 % fewer calls over a game). Same decisions
  as v2.0.0; the gain is in op2-rs's x86 interpreter, where every call is expensive.
- **Builds from a fresh clone again:** `kern/src/cpp/build/` was caught by `.gitignore` in v2.0.0 and is now included.

## What's new in v2.0.0

- **More bases:** a founding planner decides when and where to found further bases (ore field, room for the colony,
  refuge, front outpost) by benefit against cost and risk. Missions order bases with `basis=x,y[,purpose][,beacon]`
  and follow them with new status codes (10, 11, 12, 200+N); the old `aussenposten=` still works (size ignored).
  Distant bases are built by convoy, rare ore is supplied for ordered bases, lost bases are rebuilt.
- **Large maps and world maps:** maps up to 1024 × 512; on world maps (512 wide and more) the AI computes distances,
  terrain and attack routes across the seam.
- **No more frame drops:** big computations are spread over ticks; with six AIs on a 512-wide map no call takes longer
  than 16 ms after the start.
- Combat and troop networks are built in; research costs and lab types are read from the game instead of a table.
- The Rust code uses English identifiers now (`cpp::world::World`, `cpp::step`, ...). The mission interface, the DLL
  exports and the bridge call numbers are unchanged: missions built for 1.x run with the new `op2ki.dll`.
- New: [INTEGRATION.md](INTEGRATION.md), the complete interface description in English (German:
  [EINBINDEN.md](EINBINDEN.md)).

## Playing

Ready-built files are in [`fertig/`](fertig/) ("ready"). Copy them into the `OPU` folder of an Outpost 2
installation with the OPU update:

- `op2ki.dll` – the AI itself, always required
- `cDuGegenKI211.dll` – **you against the AI** on mp2_11
- `cDuGegenKI.dll` – **you against the AI** on mp2_08
- `cKIKRR<map>.dll` – **AI against AI** to watch, one per map: mp2_05, mp2_08, mp2_11, mp4_05, mp4_08, mp4_12,
  on4_03, on6_01, on6_03

Start a mission through the launcher (`OPU\op2launcher.exe cDuGegenKI211.dll`). The maps ship with the game and
are not included here.

**You against the AI:** you play Eden, the AI plays Plymouth. Both start with the same base: command center,
structure factory, tokamak, ore smelter, 2 agridomes, residence, standard lab, 2 ConVecs, robo-miner,
robo-surveyor, 2 cargo trucks and an earthworker, plus 26 workers, 13 scientists, 15 children, 8000 ore and 3000
food. Chance decides which corner you get. Whoever has no core buildings left (command center, factories, smelter,
tokamak, agridomes, residence, labs) loses.

At the start the message window must show **"KI: Rust-KI (op2ki.dll) geladen"** (Rust AI loaded). Without
`op2ki.dll` next to the mission there is no opponent (and in "you against the AI" no start base); the message window
says so.

**Watching:** the `cKIKRR*.dll` missions let two AIs play each other. With the environment variable
`OP2KI_KAMERA=1` the view follows the fighting.

**Saved games** are not supported: the AI keeps its state only in the running game.

## Logs

Every game writes to `OPU\logs`:

- `<mission>-KI.jsonl` – every decision of the AI with its reason (what, where, why)
- `Aufzeichnung-<date>-<time>.jsonl` – in "you against the AI", everything you do (units, colony, end of game)

Files `KI-Parameter-P1.txt` or `KI-Parameter-P2.txt` in `OPU\logs` change the AI; remove them for a normal game.

## How the AI works

The AI was translated function by function from an earlier C++ AI into Rust and then developed further. Rust is
now its only source; the missions contain no AI of their own.

| Area | Where | In short |
|---|---|---|
| Flow | `kern/src/cpp/flow` | start, step per tick, parameters, decision log |
| Planning | `kern/src/cpp/planning` | situation picture, urgencies, what to build next |
| Building | `kern/src/cpp/build`, `preplan.rs` | building sites, layout plan, tubes, workers |
| Ore | `kern/src/cpp/ore` | beacons, mines, truck routes, rare ore, vehicle choice |
| Research | `kern/src/cpp/research` | fixed opening (nursery, university, path to the Lynx), then tech tree forecast (benefit per cost, military share times ten, armor against the enemy's weapons, speed, prerequisites of buildable units, keeping a line), labs, training |
| Military | `kern/src/cpp/combat`, `pairing.rs` | early defense (earliest attack from Lynx research, build time and path to the nearest enemy base), army target, guard area around all base buildings, weapon choice by matchups, raids, base attack |
| Combat | `battle.rs`, `battle_net.rs` | close combat by a learned network (`gefecht_netz.txt`) |
| Two routes | `parallel.rs`, `terrain.rs` | attacks over two separate paths when the terrain has them |
| More bases | `second_base.rs`, `founding.rs`, `purposes.rs` | up to seven further bases: the founding planner weighs benefit against cost and risk (ore field, room for the colony, refuge, front outpost); each base is supplied from home or runs itself with its own factories, colony and guard; in mission mode also on command (`basis=`) |
| Terrain | `expansion.rs`, `combat/march.rs` | guard behind the pass and towers at narrow passes; the attack force gathers on the march |
| Mission mode | `mode.rs`, `roles.rs`, `districts.rs` | difficulty, roles, bases on command; districts, tubes first, spaceport fortress |
| Mission commands | `order.rs` | script phases (build/research/vehicle lists), attack and defence orders, settings during the game; status reports back to the mission |
| Walls | `wall.rs` | remembers recorded walls so no building is planned on them; build order: first connect buildings with staff, then guard towers (tube to the command center), walls last |

The AI sees the game only through the `World` trait in `kern/src/cpp/world.rs`. In the DLL,
`dll/src/extern_world.rs` maps it onto a call interface the mission passes in, and
`missionen/gemeinsam/op2ki_bruecke.hpp` answers those calls with the OP2 API. Both files are generated from the trait
by `werkzeug/bruecke.py`; a mission itself is only map data plus a call to `op2ki::start` and `op2ki::schritt`
(`missionen/gemeinsam/op2ki.hpp`).

## Mission mode and your own missions

With `missionsModus=1` the AI plays a mission instead of a multiplayer game: difficulty from the game, roles
(aggressive, defensive, colony, plunderer), new bases on command (`basis=x,y[,purpose]`), districts and walls from the
terrain, an army that patrols in front of the base, spiders, upgrades to Panther and Tiger, MHD and solar power.
During the game the mission can give orders (`op2ki::befehl`): script phases where the AI builds and researches only
what it is told (basic supply keeps the colony alive), attacks with a chosen target, kind and units, defence orders;
`op2ki::status` reports back, and the orders survive save/load.
To use the AI in your own mission (or from a mission editor) you only need three headers and `op2ki.dll`; see
[INTEGRATION.md](INTEGRATION.md) (English) or
[EINBINDEN.md](EINBINDEN.md) (German).

## Simulator

[`sim/`](sim/) plays op2-ki against op2-ki on op2-sim in seconds and writes the same decision log as the game. It is
also the reference implementation of the `World` trait for another engine. Setup and options in
[sim/README.md](sim/README.md).

## Building

Both are 32-bit Windows DLLs. Details (also cross-building on Linux) in [BAUEN.md](BAUEN.md) (German).

```
rustup target add i686-pc-windows-msvc
cargo build --release -p op2ki-dll --target i686-pc-windows-msvc

git clone https://github.com/OutpostUniverse/OP2MissionSDK.git
cmake -S missionen -B build -A Win32 -DOP2SDK_DIR=<path>/OP2MissionSDK
cmake --build build --config Release
```

## License

GPL-3.0-or-later, see [LICENSE](LICENSE), for the code in this repository (copyright 2026 fefi-byte). The missions are built against the
[OP2MissionSDK](https://github.com/OutpostUniverse/OP2MissionSDK) of Outpost Universe, whose OP2Helper and HFL parts
are compiled into the mission DLLs in `fertig/`. Outpost 2 itself is not included.
