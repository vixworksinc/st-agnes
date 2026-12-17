# Map editor

A mouse-first editor for the RON maps (format: `docs/maps.md`). It opens a map exactly as `--map` does,
lets you fly round it, click things, drag handles, type numbers, add and delete, and writes the change
back into the `.ron` file that defines the item. Only the changed value is replaced, so comments,
layout and everything you did not touch stay as written.

```
cargo run --release -- --edit assets/maps/test.ron     # any map file (no file: the test map)
cargo run --release -- --edit-shot                     # scripted run: pictures of every screen into
                                                       # shots/edit*.png, then quits (writes nothing)
```

The first run shows a welcome and a five-step tour (click, drag an arrow, add, undo, save); **Tour**
in the top bar plays it again and **?** shows a one-page cheat sheet. Everything has a hover tooltip.
This file is only a reference.

## The screen

- **Top bar**: Open, New map (template with a floor, four walls and a light), Save, Reload; Undo, Redo,
  History (every change, click one to go back to it); tools Select / Move / Resize / Rotate; Add,
  Duplicate, Delete; Top view, Home, Walk mode, Snap. Keys are shown on the buttons and are optional.
- **3D handles** on the selection: arrows (Move), square face handles (Resize), a ring (Rotate). The
  label by the mouse shows the distance and the snap. Shift = fine (a fifth of the grid). Boxes turn
  in quarter turns; props, pieces and groups turn freely in 15 degree steps (5 with Shift). A whole
  drag is one undo step.
- **Right panel**: plain-language details, X / Height / Z and Width / Height / Depth in metres (click and
  type, or press and drag sideways), turn buttons, a material picker with swatches, and **Advanced**
  (the item's settings as written, read only).
- **Add**: a palette (Wall, Floor, Door frame, Window, Column, Stairs, Prop, Light, Decal) and
  ready-made things (Small room, Table, Crate, Lamp post). A see-through preview follows the mouse; click
  to place (snaps to the grid). Items go at the end of the root file's `items`.
- **Camera**: right mouse + WASD (Q/E down/up, Shift faster), wheel zooms, `F` flies to the selection,
  Home gives an overview, Top view is an orthographic plan (wheel zoom, Q/E cut away roofs; clicking
  selects, editing is off). **Walk mode** (`F4`) drops you into the map as the player; `Esc` or `F4`
  returns to editing.
- **Status bar**: the current tip, what the mouse is over, and "Unsaved changes" / "All changes saved"
  (also on the Save button and in the window title).

## Safety

- Save copies each file it is about to change into a `.backups` folder next to it
  (`name.ron.20260131-235959.bak`, newest 200 kept), then writes through a side file and a rename.
- Nothing is written if the map would be broken: the map is parsed and checked as the game checks it
  (unknown materials, duplicate names, bad fields). Problems that were already in the file do not
  block saving a fix. The error is in plain English with **Jump to the problem**.
- A file changed by another program since it was read is never overwritten.
- Unlimited undo / redo across files. Deleting a group, room or prefab (or an item used several times)
  asks first; so do quitting (window close too), opening another map and Reload with unsaved changes.
- Edits that would leave a file unparseable are refused before they happen.

## Notes

- An item inside an `Include`d room or a prefab is edited in the file that defines it; a prefab used
  three times is one source, all copies move (the others show an orange box).
- Named numbers (`$LEVEL`, `$(LEVEL * 2)`) stay named: a move writes `$(LEVEL + 0.5)`. Turning a
  `min`/`max` box needs plain numbers.
- The world only changes when you save (hot reload). **F3** is live preview: save 0.6 s after each
  change (with a backup each time, so use it sparingly).
- The camera is lit evenly with fog and ambient occlusion off.
- The interface scales with the window height (1.0 at 720p up to 3.0 at 4K).

## Code

`src/maps/editor/`. Pure and unit-tested (`cargo test --release editor`): `edit` (text edits, undo
records), `gizmo_math` (snapping, ray/axis maths, turning), `problems` (plain-English errors), `tour`,
`templates` (Add menu, new map), `backup`, `log` (history list), `typing`, `tips`, `actions` (what
buttons exist), `state`. With the world: `ops` (what every button does), `input`, `gizmo`, `chrome`,
`panel`, `dialogs`, `walk`, `select`, `save`, `ui`, `theme`, `shots`.
