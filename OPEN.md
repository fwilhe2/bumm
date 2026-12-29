# Open items

The levels: guards who come later appear at their posts, so these have to be out
of sight; the check only looks from where the marker leads. The bot never uses cover or grenades,
and now and then gives up where a player would not.

# Real bodies for the guards

As of 28 December 2026. Delete what is done.

## Where it stands

`src/people.rs` puts a body of [bevy-human](https://github.com/jCzachor6/bevy-human)
1.0.0 on every guard. In a frame:

1. `foes::animate` works out an `Act` (way, aim, reload, throw, flinch …) and
   keeps it in `Manner.act`.
2. `steer` puts the body at the guard's feet, hips first, and chooses one of
   three sets of clips: calm, alert, low. `wince` plays a `Hit_*` clip where a
   bullet struck, `feel` sets the face.
3. bevy-human plays the clips. Then `hold` turns the spine to the target,
   brings the arms to the gun (`figure::arms`), turns the head
   (`figure::gaze`), and moves the guard's parts and hit zones to the skeleton.
4. Shot, `foes::fall` makes the ragdoll and sends `Fallen`; `collapse` ties the
   joints to its pieces, and `lie` moves them along.

The clay soldier is there until a body is ready, without `assets/packs`, with
`BUMM_PEOPLE=clay`, and in all tests.

Looked at in pictures, all in the yard and the first two levels: standing,
walking, running, aiming, crouching behind cover, throwing a grenade, flinching
and falling, from all sides; vest, pack, helmet, holster and boots sit right,
hands hold the gun. Seen as single pictures, not as a film.

## 1. Look at it as a film

- Do feet slide when they turn on the spot? No clip steps then; `Turn90_L`
  and `Turn90_R` are in the package.
- Do gait, crouching and standing up run into each other without a jerk?
- From clay to real is a sudden change when a body is ready.
- The faces look right from 0.6 m; whether they change well in a fight
  (`feel`) has not been seen.
- The neck is under a scarf (`figure::scarf`), as the shirts are cut low. Does
  it cut into the chin when they look down?

For pictures: `BUMM_WATCH="0,2.8,0.6,1.6"` keeps the camera on the first
guard, `-1` instead of `0` on whoever throws; `BUMM_HIT=2:15,4:500` hurts and
then kills them. `BUMM_STEP=0.033` makes it independent of the computer. Set
`RUST_LOG=warn,rodio=off`: under load the sound stream broke once and logged
600 MB in a few minutes. That is worth a look of its own.

**Bullets**: with a real body the hit zones follow the skeleton, without one
the clay pose. So what a bullet hits can differ a little between the game and
the tests.

## 2. What it costs

Measured on 28 December 2026 in the first level, 1280 x 720, with real bodies,
on a Radeon 500 (Polaris 12) **on battery**, which slows it down:

| | low | medium | high |
|---|---|---|---|
| ms a frame, median | 28 | 34 | 57 |

- Of that the bodies are some 4 ms. On the mains medium took 19 ms, with other
  programs running; low and high were not measured there.
- The graphics card is what limits it: in a release build the computer itself
  needs 4 ms a frame and 1 ms a step of the simulation. Most of it goes with
  the number of pixels, so a picture drawn smaller and scaled up would help
  most; each step of the sun's shadows is another 2 to 4 ms.
- `BUMM_BENCH=6 BUMM_QUALITY=high cargo run --release` measures. Look whether
  the laptop is plugged in first.

- One level of detail (`people::LEVEL`, L1) for everybody. Making another one
  from the same body takes 3 to 26 s of a core here, and it is forgotten when
  nobody uses it; so changing with the distance was worse than none.
- One hidden body of each recipe stays, so that later guards are there at once.
- Bodies come from `cache/humans` (limit 1 GiB, can be deleted) after the
  first start, which paints them.
- If it is too much: `F2`, or `BUMM_PEOPLE=clay`.

## 3. How they fight

- `wits.rs` decides, `foes::act` does it, `ways.rs` knows the way. The tests
  `a_squad_fights_from_cover_*` print how much of a fight goes on behind cover,
  how many shots and grenades there were, and how long one got nowhere.
- Balance was only worked out by the tests, not played by a person: somebody
  who stands still in the open among five of them was dead three seconds
  after the first hit; `harm_to_player` then went from 0.32 to 0.26, which was
  not measured again. Numbers: `FoeSpec` and `harm_to_player`, both in `F1`.
- They cover only behind what is chest high, not round corners, and do not
  climb.

## 4. Before it is passed on

- `cargo test`, and look at `people.rs` in both states: with and without packs.
- `.github/workflows/release.yml` has not run yet: start it by hand before the
  first tag. New ground are the C++ painter with MSVC and on macOS, and the
  packages on Windows.
- After a change of dependencies write `licenses/crates.md` anew. It takes
  several minutes of all cores; run it alone.
- Whoever passes on a build names `infinite_props` (MPL-2.0) and its source,
  see THIRD-PARTY.md. The menu does (`menu::CREDITS`): keep its version right.
- `assets/humans` are changed files of bevy-human's repository. They are noted
  as MIT because its CC0 terms speak only of the packages.

## 5. Later: libraries and assets

Versions and licenses of the crates were looked up on crates.io on
28 December 2026; all fit Bevy 0.20 (and avian 0.8 where they use it). Nothing
here has been tried. The assets' licenses are as their pages or search results
state them: check the license in the download, and note it in THIRD-PARTY.md.

| What | License | What for |
|---|---|---|
| [bevy_hanabi](https://github.com/djeedai/bevy_hanabi) 0.20.0 | MIT or Apache-2.0 | Smoke, dust, sparks on the GPU. Measure first |
| [bevy_seedling](https://github.com/corvusprudens/bevy_seedling) 0.9.0 | MIT or Apache-2.0 | Sound with effects, in place of rodio, whose stream broke |
| [Free Firearm Sound Library](https://opengameart.org/content/the-free-firearm-sound-library) | CC0 | Recorded shots; 194 MB, take a few |
| [Kenney Impact Sounds](https://kenney.nl/assets/impact-sounds) | CC0 | Steps on concrete, wood, grass; impacts |
| [KayKit Character Animations](https://kaylousberg.itch.io/kaykit-character-animations) | CC0 | Aiming, shooting and reloading with two hands. Another skeleton, so they have to be adapted |

Not ready: `bevy_steam_audio` (Bevy 0.18) and `bevy_firework` (0.19). Not
found: a CC0 vest or helmet of today, and CC0 sounds of bullets passing by.
Sound files would need a decoder feature of Bevy, which is off, and would end
"every sound is worked out by the code".

## Working on it

- Use `cargo build`, not `cargo check`: that compiles all dependencies a
  second time. From nothing it took over 25 minutes under load; bumm alone
  takes about a minute.
- The skills in `.claude/skills` describe the plugin. Their tools `human_tool`
  and `human_stage` (pictures of a recipe without the game) are not installed.
