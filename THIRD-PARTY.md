# What bumm uses of others

bumm itself is MIT or Apache-2.0. What it is built from and shows is below,
with the licenses; their texts are in [`licenses`](licenses).

## Bodies of the opponents

| What | Version | License | Where it is | Made by |
|---|---|---|---|---|
| [bevy-human](https://github.com/jCzachor6/bevy-human): the crates `bevy_human`, `bevy_human_hair`, `human_core`, `human_face`, `human_assets`, `human_clothes` | 1.0.0 | [MIT](licenses/bevy-human-MIT.txt) | `Cargo.toml` | jakubczachor |
| [Infinite Props](https://infiniteprops.dev) runtime: the crate `infinite_props`, C++ that paints skin and faces | 2.2.0 | [MPL-2.0](licenses/infinite_props-MPL-2.0.txt) | comes with bevy-human | the Infinite Props authors |
| `assets/humans/*.human.json`: made from `rafael`, `kofi`, `jiro` and `torben` of bevy-human's cast; other clothes, no hair | 1.0.0 | [MIT](licenses/bevy-human-MIT.txt) | here, changed | jakubczachor |
| Package `human.core`: the body | `hm08-v1` | CC0 1.0 | fetched | [MakeHuman](https://github.com/makehumancommunity/makehuman2) |
| Package `human.wardrobe`: shirt, trousers, boots | `sewn-hm08-v4` | CC0 1.0 | fetched | bevy-human |
| Package `human.motion`: standing | `people-v1` | CC0 1.0 | fetched | bevy-human |
| Package `ual.core`: skeleton, walking, running, crouching | `desktop-ual1-v3` | CC0 1.0 | fetched | [Quaternius](https://quaternius.com), Universal Animation Library |

The packages are not in this repository: `scripts/fetch-packs.sh` gets them
from bevy-human's release and checks their digest. Each has its `notices`
and a `provenance.json`; the terms of all are in
[`licenses/bevy-human-packs.md`](licenses/bevy-human-packs.md).

**MPL-2.0** is the one license here that asks for something: whoever passes on
a built bumm has to say that `infinite_props` is in it, under the MPL-2.0, and
where its source is: <https://crates.io/crates/infinite_props/2.2.0>. It holds
for the files of that crate only, not for bumm's. Changed files of it would
have to be published; bumm changes none. The menu says it (`L`), and the
archives that `.github/workflows/release.yml` makes have this file and
`licenses` in them.

## Crates

All others are under permissive licenses. `licenses/crates.md` lists every
crate with its version and the full text of its license. Among them is
`epaint_default_fonts` with fonts under OFL-1.1 and the Ubuntu font license.

`deny.toml` says which licenses are allowed:

    cargo deny check licenses bans sources

After a change of dependencies write the list anew
([cargo-about](https://github.com/EmbarkStudios/cargo-about) 0.9.3):

    cargo about generate about.hbs -o licenses/crates.md

## For working on bumm, not part of the game

| What | Version | License | Where |
|---|---|---|---|
| Skills for Claude Code: `bevy-human-integrate`, `bevy-human-clothes`, `bevy-human-bodies-and-faces` | bevy-human 1.0.0, commit `92d18fc` | MIT, text in each folder | `.claude/skills`, unchanged |
