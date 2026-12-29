# bumm

A small first person shooter, written with [Bevy](https://bevyengine.org) and
[avian](https://github.com/Jondolf/avian): three levels, and a yard to shoot,
throw and blow things up in. Every shape, texture and sound is worked out by
the code, but for the bodies of the opponents, which
[bevy-human](https://github.com/jCzachor6/bevy-human) makes.

- **Levels** with things to do: keys and locked doors, switches, fuel to blow
  up, guards who come when something happens, checkpoints. The marker shows
  where to go next.
- **What lies about**: guns, rounds, health, armour, grenades. In the levels
  rounds run out (only the pistol's don't), and health comes back by itself
  only up to 35.

- **Guns** with real numbers: pistol, carbine, pump shotgun and scoped bolt
  action. Bullets fly, slow down, drop, go through planks and glance off steel.
- **Things**: crates, drums, petrol, gas bottles that fly off when holed,
  cinder block walls, glass, melons, tyres. Carry them by hand, or use the
  *lifter* to pull, hold and throw them.
- **Opponents** who guard an outpost, hear shots, call each other and shoot
  with the same bullets. They run to cover, rise from it to shoot in turns,
  duck when bullets pass, throw grenades at whoever sits still, run from
  yours, and come looking. They have faces, blink and look at you; their legs
  walk as recorded from real people, their arms hold the gun wherever it goes,
  and shot, they flinch, or fall out of whatever they were doing.
- **Signs**: where a shot came from, bullets that crack past, a warning of
  grenades. Nobody notices you before your first step or shot.
- **Moving**: run, slide, climb over cover. How much the view
  bobs is a number in the panel.

![The yard at sunset](docs/yard.jpg)

| | |
|---|---|
| ![The relay station](docs/relay-station.jpg) | ![A guard](docs/guard.jpg) |

## Run

    scripts/fetch-packs.sh
    cargo run --release

The script gets 75 MB that the opponents' bodies are made from; without them
they are made of clay (`BUMM_PEOPLE=clay` does that too). At the first start
the bodies are painted, which takes a while; then they are kept in
`cache/humans`. A C++20 compiler is needed for that painter.

The first build takes long.

### Build dependencies on Linux

Besides Rust, the build needs a C and C++ toolchain, pkg-config and the headers
of ALSA (sound), libudev (gamepads), X11 and Wayland with xkbcommon (windows).

Debian and Ubuntu:

    sudo apt install build-essential pkg-config libasound2-dev libudev-dev \
        libx11-dev libxkbcommon-dev libxkbcommon-x11-0 libwayland-dev

Fedora:

    sudo dnf install gcc gcc-c++ pkgconf-pkg-config alsa-lib-devel systemd-devel \
        libX11-devel libxkbcommon-devel libxkbcommon-x11 wayland-devel

### Ready-made builds

The [releases](https://github.com/fwilhe2/bumm/releases) have the game for
Linux, macOS and Windows, each for x86-64 and Arm, with all that the bodies
need. Unpack it and start it from its own folder: `saves/`, `presets/` and
`cache/` are looked for, and made, where it is started.

    cd bumm-linux-x86_64 && ./bumm

The Linux builds need glibc 2.39 or newer (Ubuntu 24.04, Debian 13, Fedora 40)
and a Vulkan driver. The builds are not signed. macOS refuses them until
`xattr -dr com.apple.quarantine bumm-macos-arm64`; Windows warns, and starts
them after *More info*, *Run anyway*.

`.github/workflows/release.yml` makes them: push a tag, and a while later there
is a release.

    git tag v0.1.0 && git push origin v0.1.0

Started by hand (*Actions*, *Release*, *Run workflow*) it builds the same
archives without releasing anything.

## Controls

All three work at any time, without choosing one. The game starts with a menu:
up, down or the wheel choose a level or the yard, Enter, a click or A starts.

| | mouse + keys | keys alone | Xbox pad |
|---|---|---|---|
| walk | W A S D | W A S D | left stick |
| look | mouse | arrows | right stick |
| fire | left button | F, Enter | RT |
| aim | right button | Q (stays), right Shift | LT |
| run | left Shift | left Shift | L3 |
| jump, climb what is chest high | Space | Space | A |
| crouch; out of a run: slide | Ctrl, C | C (stays) | B, R3 |
| reload | R | R | X |
| grenade | G | G | LB |
| take, put down, press | E | E | RB |
| next gun | wheel, 1–5 | 1–5, X | Y, D-pad left/right |
| put a thing down (yard) | B | B | D-pad up |
| choose which | V | V | D-pad down |
| slow motion | T | T | Back |
| pause, shows this | Esc | Esc | Start |

`F1` opens a panel with the numbers of guns, walking, physics and opponents.
`F2` changes how well the picture is drawn: low, medium (at the start) or high,
with shade in every corner, light in the air and blur (`BUMM_QUALITY=high`).
`F5` puts everything back, or starts the level again, `O` changes the sky, `M` mutes, `F11` is full
screen. Without a mouse and with a pad the aim is helped a little; the panel
has a number for that too. Menu and numbers are as large as the window has room
for.

`P` in the pause (Y on the pad) is for taking pictures: menu, numbers and gun are
gone, and the camera flies with W A S D, Q and E, or the sticks and bumpers.
Enter, a click or A keeps what it sees in `saves/pictures/`. `L` (X) says who
made what is in the game.

How well it is drawn, full screen, sound, the numbers under *Controls and view*
and the best time in each level are kept in `saves/settings.ron`. A time only
counts with all other numbers as they are by default.

## For experiments

| | |
|---|---|
| `src/guns.rs` | the guns' numbers and handling |
| `src/ballistics.rs` | what bullets do on their way |
| `src/props.rs` | the things: add a `Kind`, its `make` and its `shape` |
| `src/lift.rs` | hands and lifter |
| `src/foes.rs` | opponents: `see`, `act`, `suffer`, `fall` |
| `src/wits.rs` | what they make up their minds to do: cover, grenades, searching |
| `src/ways.rs` | the grid they find their way on |
| `src/levels.rs` | the levels: maps of letters, see below |
| `src/scenery.rs` | what is only to be looked at: shade, pipes, grass, the land beyond the walls |
| `src/mission.rs` | flags, doors, switches, zones, going from place to place |
| `src/items.rs` | what can be taken by walking over it |
| `src/yard.rs` | what stands where in the yard |
| `src/sculpt.rs`, `src/figure.rs` | clay that people and gloves are made of (after [tod](https://github.com/fwilhe2/tod)), and the soldier: `pose` says where every part is |
| `src/people.rs`, `assets/humans` | real bodies: who they are, and how they are brought to do what `figure` says |
| `src/walker.rs`, `src/player.rs` | walking, sliding, climbing; the eyes |
| `src/harm.rs` | layers, surfaces, blasts, knocks |
| `src/armoury.rs`, `src/viewmodel.rs` | the guns' looks and movement |
| `src/effects.rs`, `src/sound.rs`, `src/hud.rs` | what one sees and hears |
| `src/lens.rs` | how well it is drawn |
| `src/settings.rs`, `src/loading.rs`, `src/photo.rs` | what is kept, the screen before the first picture, taking pictures |

A level is a map in `src/levels.rs`: a letter is a square of 2 × 2 m, and
`common` says what each stands for; a level can have letters of its own.
Things happen by *flags*: a key, a switch, a zone, the last of a group of
guards or of targets raises one, and doors, guards and objectives wait for it.
`cargo test` checks that each level can be finished, and walks through it.

The simulation runs without a window; `cargo test` uses that. For looking at
the game unattended (`BUMM_SHOT`, `BUMM_LEVEL`, `BUMM_KEYS`, `BUMM_POSE`, `BUMM_WATCH`,
`BUMM_STEP`, `BUMM_BENCH`…) see the top of `src/tools.rs`.

## Not there yet

Opponents cannot climb, and do not talk. All uniforms are alike. A new kind of
body takes seconds to be made: until then its guard is made of clay.
[OPEN.md](OPEN.md) has the details.

## License

[MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), as you like. What bumm uses of others, and under which
licenses, is in [THIRD-PARTY.md](THIRD-PARTY.md).
