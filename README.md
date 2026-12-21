# Support Fins – supports in the model for SolidCraft

[Deutsch](README.de.md) · **English**

![A bridge with a cylinder, a ball on a stem and an arch, each with support fins](docs/vorschau.png)

A SolidCraft plugin that builds 3D-printing supports right into the model, after
[PrintFins](https://printfins.com/): under every overhang it puts thin vertical **fins**, with **tines**
on top that carry the face only at points and a flat **pad** on the bed. Tall fins are joined by
**braces**. Together they are a body of their own, `<part> Supports`, that goes into every STL or 3MF
file. The slicer no longer has to generate supports, and they come out the same on every print.

Written from scratch in Rust; no PrintFins code is used.

## Install

| Package | Language | File in the release |
|---|---|---|
| `support-fins` | German | `support-fins.zip` |
| `support-fins-en` | English | `support-fins-en.zip` |

SolidCraft does not tell plugins the app language, so each language is its own package.

In SolidCraft (0.61 or later) open **Settings › Plugins** and install from GitHub:

- English: `gbomacfly/solidcraft-support-fins@v0.1.1-en` (the current version with `-en`)
- German: `gbomacfly/solidcraft-support-fins`

SolidCraft installs only from a release with exactly one plugin zip, so each version has two releases:
`v0.1.1` with the German package (the latest release, which SolidCraft offers as an update) and
`v0.1.1-en` with the English one (not marked as latest). The English package does not find updates by
itself; install again with the new `-en` tag for a new version. Or download the zip from the
[releases](https://github.com/gbomacfly/solidcraft-support-fins/releases) and pick it with
**Install plugin…**.

## Usage

1. Lay the part down as it will be printed: Z up, the bed at the part's lowest point.
2. On the Model tab press **Support fins**. The preview shows the supports while you type.
3. **Create**. You get the body `<part> Supports`; its sketches and extrusions sit in a timeline folder
   of the same name.
4. Export (3MF/STL) or **Send to slicer**, and **turn support generation off** in the slicer.

Running it again for the same body replaces its old supports. **Remove support fins** (Plugins menu)
deletes them. Each run is one undo step.

For scripts and MCP: `support-fins-en.stuetzen` and `support-fins-en.entfernen` (German package:
`support-fins.…`); the field names are the same in both packages, e.g.
`{"abstand": 4, "richtung": "kreuz"}`.

### Part and supports as one object

If the part sits at the top of the design (not in a component), the plugin puts part and supports into
a new component `<part> Print` (field **Group part and supports**, on by default). 3MF export with "one
object per component" and **Send to slicer** then deliver them as **one object with two parts**: in the
slicer they stay together when moved or arranged, and the supports can get a filament of their own. If
the part already sits in a component, the supports are made there.

## How it works

The plugin reads the body's triangle mesh (`model.mesh`) and finds every downward face flatter than the
**overhang angle** allows. Across these areas it places vertical planes at most the **fin spacing**
apart and samples each plane in small steps with vertical rays: the supported face above, the bed or the
part below. Neighbouring free columns make up a fin's outline. It keeps its distance:

- **at the top** the **top contact gap** to the supported face (one layer, so the support breaks off),
- **at the bottom** the **bottom gap** where a fin stands on the part instead of the bed,
- **at the sides** the **side clearance** to walls, also at steps in the underside.

The fins are sketches with extrusions, so real solid bodies. The tests check on test parts that they
touch the part nowhere.

## Fields

| Field | Default | Meaning |
|---|---|---|
| **Body** | empty | Which body gets supports; empty = the only one in the design |
| **Fin direction** | Auto | along X, along Y, Cross (both) or Auto (the direction with fewer fins) |
| **Overhang angle** | 45° | measured from vertical, as in slicers |
| **Fin spacing** | 5 mm | largest gap between two fins |
| **Wall thickness** | 0.8 mm | best a multiple of the line width |
| **Top contact gap** | 0.2 mm | air between tine tips and face; 0 = touching |
| **Tine height** | 1.2 mm | 0 = straight top edge |
| **Tine pitch** | 2 mm | distance from tine to tine |
| **Tine tip width** | 0.4 mm | about one line width |
| **Bed pads**, **Pad width**, **Pad height** | on, 4 mm, 0.4 mm | narrower or left out where the part is in the way |
| **Braces**, **Brace spacing**, **From fin height**, **Brace height** | on, 15 mm, 8 mm, 50 % | join tall neighbouring fins from below; not with Cross |
| **Side clearance** | 0.4 mm | air to vertical walls |
| **Bottom gap to the part** | 0.2 mm | where a fin stands on the part |
| **Sampling step** | 0.25 mm | smaller = more exact, slower |
| **Minimum length** | 1 mm | shorter fins are left out |
| **Mesh tolerance** | 0.05 mm | chord tolerance for the mesh; very large parts are meshed more coarsely by themselves |
| **Group part and supports** | on | see above |
| **Send to slicer** | don't send | afterwards open Bambu Studio, OrcaSlicer or PrusaSlicer |

## Limits

- `model.mesh` gives at most 16,384 triangles per body; for a finer body the plugin meshes more coarsely
  (up to 27 times the mesh tolerance). The reply names the tolerance used.
- A run may send at most 256 SolidCraft commands, four or five per fin plane. For very large parts the
  plugin says so and suggests a wider fin spacing. The live preview draws without the `file` command
  group and shows only part of the fins when there are very many.
- Fins stand in vertical planes along X or Y; slanted walls are not (yet) supported.

## Permissions

`support-fins` needs the **file** command group: `sketch.insert_dxf` (the outlines go into the sketches
as DXF text; it reads and writes no files) and `file.send_to_slicer` (only with **Send to slicer**). In
the design it keeps, in its plugin data, which features belong to which supports.

## Building

Needs Rust (`rustup` installs the Wasm target from `support-fins-src/rust-toolchain.toml`),
`cargo install wasm-tools`, Python 3 and `solidcraft-cli` (ships with SolidCraft).

```sh
./build.sh                                   # both packages into dist/
for p in support-fins support-fins-en; do
  solidcraft-cli plugin check $p && solidcraft-cli plugin test $p --require-cases
done
(cd support-fins-src && cargo test --release)
```

Planning without the SolidCraft window:

```sh
cd support-fins-src
cargo run --release --bin plan -- part.stl '{"abstand": 4}'   # or model.mesh's reply as .json
solidcraft-cli run script.json --in part.sc --save with-supports.sc
```

CI builds and tests every push. A release (CI makes `v<version>` and `v<version>-en`): raise the version in `gen_manifest.py` and
`support-fins-src/Cargo.toml`, add to `CHANGELOG.md`, then `git tag v<version> && git push --tags`.

## Layout

| Path | Contents |
|---|---|
| `support-fins/` | German package: `plugin.json` (from `gen_manifest.py`), icon, test cases with test designs |
| `support-fins-en/` | English package: `plugin.json` and test cases |
| `support-fins-src/src/mesh.rs` | mesh, winding, grid for vertical rays, free stretches |
| `support-fins-src/src/fins.rs` | overhangs, plane positions, columns, fins with tines, bed pads, braces |
| `support-fins-src/src/plan.rs` | form values, commands (sketch, DXF/lines, extrusion), command budget |
| `support-fins-src/src/lib.rs` | the Wasm component: picking the body, replacing old supports, folder, component, slicer |

## License

MIT or Apache-2.0, at your option.
