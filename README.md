# bumm

A yard to shoot, throw and blow things up in: the foundation of a first
person shooter, written with [Bevy](https://bevyengine.org) and
[avian](https://github.com/Jondolf/avian). No levels, no story. There are no
asset files either: every shape, texture and sound is worked out by the code.

- **Guns** with real numbers: pistol, carbine, pump shotgun and scoped bolt
  action. Bullets fly, slow down, drop, go through planks and glance off steel.
- **Things**: crates, drums, petrol, gas bottles that fly off when holed,
  cinder block walls, glass, melons, tyres. Carry them by hand, or use the
  *lifter* to pull, hold and throw them.
- **Opponents** who guard an outpost, hear shots, call each other, shoot with
  the same bullets and fall as ragdolls.

## Run

    cargo run --release

The first build takes long. On Linux Bevy needs a few system libraries, see
[its list](https://github.com/bevyengine/bevy/blob/main/docs/linux_dependencies.md).

## Controls

All three work at any time, without choosing one.

| | mouse + keys | keys alone | Xbox pad |
|---|---|---|---|
| walk | W A S D | W A S D | left stick |
| look | mouse | arrows | right stick |
| fire | left button | F, Enter | RT |
| aim | right button | Q (stays), right Shift | LT |
| run | left Shift | left Shift | L3 |
| jump | Space | Space | A |
| crouch | Ctrl, C | C (stays) | B, R3 |
| reload | R | R | X |
| grenade | G | G | LB |
| take, put down | E | E | RB |
| next gun | wheel, 1–5 | 1–5, X | Y, D-pad left/right |
| put a thing down | B | B | D-pad up |
| choose which | V | V | D-pad down |
| slow motion | T | T | Back |
| pause, shows this | Esc | Esc | Start |

`F1` opens a panel with the numbers of guns, walking, physics and opponents.
`F5` puts everything back, `O` changes the sky, `M` mutes, `F11` is full
screen. Without a mouse and with a pad the aim is helped a little; the panel
has a number for that too.

## For experiments

| | |
|---|---|
| `src/guns.rs` | the guns' numbers and handling |
| `src/ballistics.rs` | what bullets do on their way |
| `src/props.rs` | the things: add a `Kind`, its `make` and its `shape` |
| `src/lift.rs` | hands and lifter |
| `src/foes.rs` | opponents: `see`, `act`, `suffer`, `fall` |
| `src/yard.rs` | what stands where |
| `src/harm.rs` | layers, surfaces, blasts, knocks |
| `src/armoury.rs`, `src/viewmodel.rs` | the guns' looks and movement |
| `src/effects.rs`, `src/sound.rs`, `src/hud.rs` | what one sees and hears |

The simulation runs without a window; `cargo test` uses that. For looking at
the game unattended (`BUMM_SHOT`, `BUMM_KEYS`, `BUMM_POSE`, `BUMM_BENCH`…) see
the top of `src/tools.rs`.

## Not there yet

Opponents find their way with feelers only and get stuck behind big things;
they do not look for cover. Ragdolls have no knees or elbows.

## License

MIT or Apache-2.0, as you like.
