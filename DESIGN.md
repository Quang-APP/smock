# Smock interface design language

Smock is a canvas-first painting tool, not a dashboard. The work is the picture;
controls should be quiet, immediately legible and useful. This document is the
design contract for new editor features and lessons. Use the existing paint
Properties panel, toolbar and layer rows as the reference, not a generic app kit.

## Principles

- **Show the thing.** Colors, masks, material thumbnails, gradients and
  adjustment ranges are visual controls, not paragraphs. A ramp or thumbnail
  must represent an actual editable value or actual document state. Do not
  invent a histogram, preview or button to decorate an empty area.
- **Keep the canvas central.** The rail, options and sidebar stay within the
  existing editor layout. Preserve the canvas coordinate transform and the
  separate scrollable Properties and Layers regions. Selection may replace
  Properties content; it never relocates Layers or the divider.
- **One action, one place.** Use existing icons and shared helpers. The same
  action has the same label/icon/shortcut whether invoked from a menu, button
  or keyboard. Show a selected state only for a selected value or real toggle,
  and an eye only for actual visibility.
- **Make unfamiliar actions discoverable without teaching at every moment.**
  Compact visual controls first; a short tooltip or a course step explains
  meaning and consequences. Keep setup, destructive-operation confirmation,
  errors and necessary safety guidance explicit; remove repeated passive prose.
- **Respect the artwork and the hardware.** Neutral surfaces do not tint color
  judgment. Never allocate document-sized resources to draw interface chrome.
  Use cached thumbnails, bounded geometry, dirty redraw and coalesced undo.

## Existing tokens (logical points)

Source of truth: `src/ui/theme.rs`, `widgets.rs`, `motion.rs` and the palette
in `side.rs`. Use the shared theme colors rather than separately chosen grays.

| Element | Value / convention |
| --- | --- |
| Window/editor surfaces | `theme().table`, `panel`, `raised`, `hover`, `line`; dark/light variants |
| Text | `theme().text` primary; `dim` metadata and disabled state; `on_text` on selected tile |
| Type | Bricolage regular 12–13 pt, bold 13–15 pt for controls; 17–19 pt for dialog heads |
| Sidebar | 264 pt; 12 pt inset each side; 240 pt content; 6 pt between controls |
| Control sizes | small icon 24 pt, main toolbar icon 32 pt, layer row 42 pt, rail tile 38 pt (compact to fit) |
| Corners | 6–9 pt for swatches/controls; 12–14 pt for larger cards/panels; use existing helpers |
| Icon | Our own two-sheet icons (`tools/sheets.py`, shared with Ply); usually 16–21 pt within hit target. Match the semantic icon already used elsewhere |
| Animation | Short 120–200 ms easing only when state changes; respect calm mode |
| Accent | `theme().on`, amber, for the main action; what is chosen sits on a tile of its icon's colour (`theme().tile(family)`) |
| Keycaps | 11–12 pt, rounded 6 pt, subtle outline; title left and actual keycap right, description below |

Scale the interface for Large Controls and platform DPI, not the artwork.
Maintain enough hit area at the declared minimum window size (820×560 physical
logical units before Large Controls multiplier); shorten or wrap controls rather
than let one region cover another.

## Icons and color

Canvas and panels stay neutral so that colors in the picture are judged without a
tint. Color lives in the icons and in what is chosen, and always says what a thing
is about. Front and back sheet in the dark theme; the light theme has deeper ones of
its own in `Family::colours`, and a test keeps both readable on the panel and on a
chosen tile.

| About | Front / back |
| --- | --- |
| Painting tools, the main action | `#ffc64d` / `#d9772e` |
| Cutting and removing | `#ff7f6a` / `#b5405f` |
| Joints, moving, selecting a region | `#3ec9b0` / `#1c7f86` |
| Shapes, stickers, symmetry, perspective | `#b79bff` / `#6a55cf` |
| Layers and files | `#6db8ff` / `#3767c4` |
| General | `#f5f1e8` / `#8f8a80` |

An icon is two sheets of paper on one another: the front one bright, the one behind
darker, a gap of the ground between them. Filled shapes, no thin outlines. Draw them
in `tools/sheets.py` and run it; look at every icon at 20 px in both themes and chosen
before keeping it. They move a little when touched, and not at all in calm mode.

## Properties and layers

- Paint: keep the established palette, hue field, color history, saved swatches
  and material controls. This is the visual reference for the other property
  modes.
- Mask: a high-contrast active mask thumbnail, its actual name/owner and a
  return-arrow action; black/white swatches (hide/reveal) plus a grayscale ramp
  directly set the existing mask brush value. The swap action obeys X. Strength
  and visibility remain in Layers; do not repeat them in a status paragraph.
- Adjustment: title is the actual effect; compact reset and add/edit-mask
  buttons. Hue uses a rainbow ramp, saturation uses neutral-to-vivid,
  brightness a tonal ramp, contrast two tonal directions and Levels three real
  black/white/gamma values. These are reference control ranges, never a measured
  image histogram. Every ramp has an actual draggable marker and an editable
  numeric value. A drag is one undo step. Wheel over a Properties slider scrolls
  that panel, not the value.
- Layers: fixed header/controls, consistent rows, independent scrolling, actual
  visibility eye and clear selected thumbnail. Preserve selection, mask
  ownership, group expansion, the divider and the document when changing
  property modes.
- Divider: separate draggable track with visible grip, sensible min/max, double
  click reset, persisted preference rather than document state.

## Tooltips and shortcuts

Use `widgets::shortcut` or `shortcut_hint`, not a string containing a fake
shortcut. Keycaps represent implemented actions in the current context. Use
`hint` for explanatory copy without a key, and `named` for accessible labels.
Do not promise a shortcut for a button that does not actually invoke the same
action; update the F1 list, command dispatch and translations together. Keycaps
do not replace visible numeric values, button labels and selection indicators.

Context submenus use the same full-height menu row, leading icon, text padding and trailing chevron as ordinary items. The chevron follows actual popup placement, the submenu is compact, and long context menus scroll within the viewport.

Examples: Ctrl+N creates a new document; Ctrl+Shift+N creates a layer in the
current document, expanding its group if needed; Ctrl+G groups an ungrouped layer, Ctrl+Shift+M adds or edits its mask, and Ctrl+M merges down. Show New Layer in the main menu and layer context menu as well as the plus button. X swaps colors or the mask
brush value (Gradient has its actual endpoint swap). The shortcut is inactive
when editing text or when its operation is not safe. Repeated keydown does not
create repeated layers.

## Language and accessibility

Use concise parallel English/Vietnamese strings in `src/vi.txt`; test the longer
translation, not just the English label. Color is not the sole indicator:
outlines, selected tiles and marker shapes communicate interaction. Expose
readable widget labels, useful tooltips, keyboard navigation and editable
numeric values where precision matters. Test keyboard focus and Escape/Enter.

## Release visual and functional checklist

- Verify the actual compiled app (not a design mockup), light/dark, EN/VI, 1360×850,
  1024×720, 820×560 and Large Controls. Check toolbar, popup, tooltip and
  sidebar clipping, overlap, text wrapping, scroll affordances and every hit area.
- Switch paint → mask → owner → adjustment and group states without a jump.
  Drag/reset the divider, scroll each pane independently and reopen to test
  persistence. Test the rendered output, thumbnail, visibility and undo/redo.
- For each real adjustment, test pointer drag and numeric precision, min/max,
  reset/add or edit mask, disabled state, undo and the visible output. Do not
  advertise a nonfunctional control or a visual-only preview.
- Use Ctrl+Shift+N and toolbar plus on a normal layer and inside a group; verify
  no accidental New document, repeat-created layers or keyboard shortcuts while
  typing. Verify Ctrl+N separately and inspect the F1 list and hover keycaps.
- Keep existing GPU/document tests, Linux and Windows compilation, installer
  and software Vulkan smoke tests green. If physical tablet hardware or a
  platform GUI is not available, say so explicitly rather than claiming it ran.
