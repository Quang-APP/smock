# Smock

A light, native drawing and painting app for illustration, pixel art, and game textures, written in Rust. Paint on a flat canvas or directly on a low-poly model, with the same tools and a live connection to Blender.

**[Download Smock for Linux or Windows](https://github.com/Quang-APP/smock/releases/latest)** · English and Vietnamese · [Hướng dẫn tiếng Việt](HUONG-DAN.md)

![Smock painting workspace with a coastal illustration, atmospheric glow layer, masked Hue and Saturation adjustment, and the Properties and Layers sidebar](docs/screenshots/painting.png)

*Illustration workspace: an imported original coastal illustration with a new radial glow, a non-destructive color adjustment, and its painted layer mask.*

## What you can do

- **Draw and paint:** 35 pressure-sensitive brushes sorted by what they are for in a game (basics, characters, nature, effects, trims and textures), sharp pixel art, seamless patterns, and editable vector shapes.
- **Keep control of many layers:** move, resize and turn a whole group or several chosen layers at once (click the group or Ctrl+click layers, then `V`), lock layers (`Ctrl+L`), and mirror the view to spot mistakes (`N`).
- **Refine non-destructively:** layer groups, masks, color adjustments, editable gradient drafts, movable symmetry guides, and a resizable Properties and Layers sidebar.
- **Paint game assets:** work on a low-poly model and its UV texture side by side, import GLB files, and connect to Blender while you paint.
- **Cut a character into parts:** draw a line around an arm or a head with the scissors (`J`). Each part gets a name, a joint and a round hidden end, and **Send to Ply** hands the figure over to [Ply](https://github.com/Quang-APP/Ply) with its skeleton. Send again after changes; the animation stays.
- **Learn as you go:** 137 drawing lessons, from line control to form, light and shadow, color, perspective, and game art.

### Brushes for more than characters

![A small game scene with clouds, pines, a campfire, a rope bridge, a stone gate with a vine, a neon ring and lightning, painted only with Smock's own brushes](docs/screenshots/brushes.png)

*Everything with a shape in this scene is a brush stroke. `cargo run --example scene -- out.png` paints it again.*

### Paint on models and textures together

![Smock's dual model and texture workspace showing a low-poly field terminal painted orange and teal, with a mint signal trace on the model and matching UV texture](docs/screenshots/texture-painting.png)

*The original field terminal model was imported as GLB, unwrapped automatically, and colored in Smock. Part fills and a hand-painted signal trace appear on both the model and the UV texture.*

### Edit a gradient before committing

![Smock's radial gradient draft over the setting sun, showing its movable center and radius handles and the Apply button](docs/screenshots/gradient.png)

*Place a radial gradient, adjust its handles, and apply it only when the light is right.*

### Build drawing fundamentals in Learn

![Smock's Shadows of a lamp lesson with rays from a nearby light source and a cast shadow on a perspective demonstration](docs/screenshots/learn.png)

*One of the built-in lessons explains how a nearby light source changes the shape of a cast shadow. Exercises use the app's own feedback and practice tools.*

## Build

You need Rust 1.95 or newer from https://rustup.rs. On Ubuntu or Zorin also: `sudo apt install build-essential pkg-config`.

```sh
cargo run --release              # start it
cargo test                       # the quick checks
packaging/linux.sh               # dist/smock-VERSION-linux-x86_64.tar.gz
packaging/windows.sh             # the Windows program and installer, from Linux
```

`packaging/windows.sh` needs `mingw-w64`, `nsis`, `zip` and `rustup target add x86_64-pc-windows-gnu`.

For quicker builds while changing things: `cargo run --profile fast`.

## Put it on GitHub

`./up.sh` (on Windows `up.cmd`) merges an update file if there is one, commits, and pushes to a private repository. It asks before each step.

## Interface design

[DESIGN.md](DESIGN.md) records the canvas-first visual language, interaction rules, and release QA checklist.

## Where things are

| Folder | What it holds |
| --- | --- |
| `src/engine` | Tiles, brushes, layers, blending on the GPU, undo |
| `src/mesh` | Reading and writing .glb, unwrapping, keeping paint when a model changes, crease shading |
| `src/studio` | What the tools do; files, export, settings; `refs.rs` reference boards, `scene.rs` perspective and solids |
| `src/ui` | The interface: panels, icons and their motion, dialogs |
| `src/course` | The drawing course: lessons as plain text, the checks, the 3D forms. See `PLAN.md` there |
| `src/vector.rs` | Shapes and SVG |
| `src/link.rs`, `blender/` | The live connection to Blender, and the add-on |
| `src/vi.txt` | All Vietnamese texts |
| `vendor` | The window library, with better pen support. See `vendor/PATCHES.md` |

The name is only in `src/brand.rs`, `Cargo.toml`, `blender/` and `packaging/`, so it is easy to change.

## License

MIT, see [LICENSE](LICENSE). What it is made with: [LICENSES.txt](LICENSES.txt).

