# Smock

A light drawing and painting app for illustration, pixel art, and game textures, written in Rust. It paints on flat images and straight on low-poly models, draws editable vector shapes, and stays connected to Blender while you work. Linux and Windows. English and Vietnamese.

Non-destructive color adjustments, movable symmetry guides, editable gradient drafts, layer groups and masks, a resizable Properties and Layers sidebar, and a 137-lesson drawing course. [Download an installer](https://github.com/Quang-APP/smock/releases/latest).

Hướng dẫn tiếng Việt, từ Blender tới Godot: [HUONG-DAN.md](HUONG-DAN.md)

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
