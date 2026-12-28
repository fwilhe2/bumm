# Open items: real bodies for the guards

As of 28 December 2026, branch `real-bodies`. Work stopped because the laptop
was full (load above 40, from other jobs too), not because something was
finished. Delete what is done.

## Where it stands

`src/people.rs` puts a body of [bevy-human](https://github.com/jCzachor6/bevy-human)
1.0.0 on every guard. In a frame:

1. `foes::animate` works out an `Act` (way, aim, reload, flinch …) as before
   and keeps it in `Manner.act`.
2. `steer` puts the body at the guard's feet, hips first, and chooses one of
   three sets of clips: calm, alert, low.
3. bevy-human plays the clips. Then `hold` turns the spine to the target,
   brings the arms to the gun (`figure::arms`), turns the head
   (`figure::gaze`), and moves the guard's parts and hit zones to the skeleton.
4. Shot, `foes::fall` makes the ragdoll and sends `Fallen`; `collapse` ties the
   joints to its pieces, and `lie` moves them along.

The clay soldier is there until a body is ready, without `assets/packs`, with
`BUMM_PEOPLE=clay`, and in all tests.

| Checked | Not checked |
|---|---|
| Builds (last at 12:25, the committed state) | **How any of it looks: no picture of a real body exists yet** |
| 28 tests passed at 12:11 | Tests after the later changes to `people.rs` (clock waits for bodies, one build at a time) and `tools.rs` |
| Clay soldiers still look right in a picture | Frame rate and memory once all bodies are there |
| `cargo deny check licenses bans sources` | `scripts/fetch-packs.sh` as a whole; its steps were done by hand, with the same digest |
| All bodies get painted, without a `HUMAN_` error in the log | |

## 1. Get a picture

`BUMM_SHOT` quits 90 frames after the last picture. It is encoded on the same
threads that paint and prepare bodies, so on a busy computer the game is gone
before the file is written: exit code 0, no picture, no error. This happened
even in a run whose bodies were all complete.

To do, in `tools::shoot`: delete an old file of that name when the picture is
taken, and quit only when all files are there and not empty, or after some
3000 frames. This was written once but never compiled, so it was left out.

Then, with a guard some 4 to 5 m from the camera (the yard's first post is at
x −2, z −34; they wander up to 7 m from it):

    RUST_LOG=info,rodio=off BUMM_SHOT=/tmp/a.png BUMM_SHOT_AT=3,4 \
        BUMM_POSE=-2,1.6,-30,0,-0.05 cargo run

`rodio=off` matters: under load the sound stream broke and logged 3.6 million
errors, 600 MB, in a few minutes. That is worth a look of its own.

## 2. Look at it, and put it right

What to look for, and where the number is. All of these are suspicions from
the code; none has been seen.

- **Vest, belt, helmet** are sculpted for the clay body and may cut into the
  real one or stand off. Sizes: `worn`, `vest`, `helmet`, `holster`, `pad` in
  `figure.rs`. Places: `fit` in `people.rs`; the head's depth there (0.075,
  0.072) is a guess. Do not scale the parts' `Transform`: the ragdoll's
  colliders take it over.
- **Hands**: the real ones are shrunk to 2 % inside the sculpted gloves
  (`Puppet::reach`). Look for a gap or a spike at the wrist.
- **Elbows and sleeves**: the arm is turned so that the elbow bends about its
  x axis. If sleeves are wrung, start at `reach`.
- **Shirt under the vest**: `linen-shirt` hangs to the hips and may show.
- **Faces and dyes**: the skills say dyes look much lighter than their
  numbers. No hair in the recipes; look at the neck under the helmet.
- **Turning on the spot**: the hips turn but no clip steps, so feet will
  slide. `Turn90_L` and `Turn90_R` are in the package.
- **Strafing and going back** are slowed down jogging clips: there is no
  walking sideways. `act.hips` already turns the legs into the way gone.
- **From clay to real** is a sudden change when a body is ready.
- **Falling**: `BUMM_KEYS` can shoot somebody. Look at neck and shoulders,
  where the skin stretches between two pieces.
- **Hits** use the old flinch only. `Hit_Chest`, `Hit_Head` and others are in
  the package and could be played as `HumanAction`s.

**Bullets**: with a real body the hit zones follow the skeleton, without one
the clay pose. So what a bullet hits can differ a little between the game and
the tests, although the commit message says the simulation is the same. The
shot itself still starts at `figure::muzzle`, the clay soldier's: compare that
with the gun that one sees, above all crouching, where the clip and the clay
pose may differ most.

## 3. What it costs

    BUMM_BENCH=10 cargo run --release
    BUMM_PEOPLE=clay BUMM_BENCH=10 cargo run --release

Measure on an idle computer. This one has a Core i7-8565U, 15 GB, and a
Radeon 500 beside the Intel graphics; the game took the Radeon.

- The first start paints four bodies, which took minutes under load, and the
  game had 2.3 GB in memory. Since then one body is built at a time and
  painted skin is not kept in memory; not measured again.
- Afterwards they come from `cache/humans` (limit 1 GiB, can be deleted).
- Up to eight dead stay (`foes::CORPSES`), now each a whole body.
- If it is too much: fewer recipes, coarser detail (`HumanLodSettings`),
  fewer dead, no `HumanFaceMotion`, or clay by default. bevy-human paints skin
  at 2048 pixels at least, so that cannot be made cheaper.

## 4. Before it goes to `main`

- `cargo test`, and look at `people.rs` in both states: with and without packs.
- Run `scripts/fetch-packs.sh` once in a fresh clone.
- Take the note about the unseen bodies out of the README.
- After a change of dependencies write `licenses/crates.md` anew. It takes
  several minutes of all cores; run it alone.
- Whoever passes on a build names `infinite_props` (MPL-2.0) and its source,
  see THIRD-PARTY.md. A place in the menu for that is missing.
- `assets/humans` are changed files of bevy-human's repository. They are noted
  as MIT because its CC0 terms speak only of the packages.

## 5. Later: libraries and assets

Versions and licenses of the crates were looked up on crates.io on
28 December 2026; all fit Bevy 0.20 (and avian 0.8 where they use it). Nothing
here has been tried. The assets' licenses are as their pages or search results
state them: check the license in the download, and note it in THIRD-PARTY.md.

| What | License | What for |
|---|---|---|
| [vleue_navigator](https://github.com/vleue/vleue_navigator) 0.17.0 | MIT or Apache-2.0 | Guards that find their way: they get stuck behind big things. The first to do. It builds the mesh and finds the way |
| [bevy_rerecast](https://github.com/janhohenheim/rerecast) 0.6.1, avian_rerecast 0.7.1, with [bevy_landmass](https://github.com/andriyDev/landmass) 0.13.0, landmass_rerecast 0.4.0 | MIT or Apache-2.0 | The same with more parts; also keeps guards out of each other's way. Only static colliders are obstacles |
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
