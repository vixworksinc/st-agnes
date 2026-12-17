# Maps as data

Levels and rooms are described in text files under `assets/maps/` (RON) and built at run time
through `world::Builder`, so geometry, colliders, lights and interactables come out exactly as the
old Rust calls (`b.wall(..)`, `b.piece(..)`, ...) made them. Change a room, save, and the game
rebuilds it. No recompiling.

Code: `src/maps/data/` (`schema.rs` the format, `parse.rs` reading and includes, `validate.rs`
checks, `build.rs` the interpreter). Tests: `cargo test --release maps::`.

## Run it

| | |
|---|---|
| `cargo run --release -- --test` | the test level, built from `assets/maps/test.ron` |
| `cargo run --release -- --map path/to/file.ron` | any map file, built like the test level |
| `--watch-maps` | rebuild when a map file changes (on by default in debug builds and with `--map`) |

**Hot reload.** The game polls every `.ron` file below the maps directory (`assets/maps`, or the
folder of the `--map` file) twice a second. When one changes it triggers the same rebuild as
Restart: the world is cleared and built again in the same window, the player back at the spawn.
A file with errors builds nothing and logs every problem (`error!`); fix it and save again.
Release builds read the files from the assets folder like other assets (`photo::assets_dir()`)
but only watch them with `--watch-maps`.

## Conventions

- Meters and degrees. Axes as in Bevy: **+X right, +Y up, -Z forward**. Yaw 0 faces -Z, yaw 90 faces -X.
- Boxes are `min` and `max` corners. The floor's top is at y = 0 on the ground floor.
- Colours are sRGB 0..1 triples; `emissive` is linear HDR.
- Whole numbers are fine where a float is expected: `(0, 4, -2.5)`.
- Unknown fields are errors, so typos are caught (`colour:` is refused).
- Names (`name: "x"`) are for hooks: Rust finds named entities and colliders, `ToggleLight` finds lights.
- Colliders are axis-aligned. A `Group`/`Use`/`Include` that holds colliders may only turn by
  multiples of 90 degrees (mirroring is fine). Visual-only items may turn freely.

## File layout

```ron
(
	spawn: (pos: (0, 0, 8), yaw: 0),            // root file only
	environment: (                               // root file only
		clear_color: (0.02, 0.025, 0.04),
		ambient: (color: (0.55, 0.65, 1.0), brightness: 60),
		fog: (color: (0.02, 0.025, 0.04), start: 25, end: 80),
		sun: (color: (0.6, 0.7, 1.0), illuminance: 350, at: (-30, 50, 20), look_at: (0, 0, 0)),
	),
	materials: { "name": (color: (r, g, b), rough: 0.5, metallic: 0, emissive: (r, g, b), alpha: 1,
	                      blend: false, texture: "grid", uv_scale: 60, tile: 1) },
	prefabs:   { "name": [ items... ] },
	items:     [ items... ],
)
```

Everything is optional. **Materials and prefabs are global**: any file of the map can use those
defined by any other, and defining one twice is an error. A material named in an item must be defined
in a file or supplied by the game (a story map passes its scanned surfaces; the shed gets `planks`,
`roof`, `door`, `galv`). `tile` is the meters one texture repeat covers on `Wall` and `Piece`.

## Items

Solid things (they add a collider):

| Item | Fields |
|---|---|
| `Solid(min, max, mat)` | a box, plain cuboid UVs |
| `Wall(min, max, mat)` | a box, texture in world space so neighbours line up |
| `Invisible(min, max)` | a collider only |
| `Slope(x: (x0, x1), z_low, z_high, y_low, y_high)` | walkable ramp of thin invisible steps (collider only; draw it with a `Deco`) |
| `Stairs(min, max, dir: X/NegX/Z/NegZ, count, mat)` | steps filling the footprint, rising along `dir` from `min.y` to `max.y` |
| `HoledWall(along: X/Z, u: (a, b), w: (a, b), y: (a, b), holes: [(u: (a, b), bottom, top)], mat)` | a wall with doors and windows; `bottom`/`top` are heights above `y.0` |
| `Slab(x, z, y, hole: (x0, z0, x1, z1), mat)` | floor or ceiling with an optional rectangular hole |
| `Prop(.., collider: (half: (x, z), height))` | see below |

Visual only:

| Item | Fields |
|---|---|
| `Piece(at, size, rot, mat, uv)` | a box with any rotation `rot: (x, y, z)` degrees, texture in its own space |
| `Deco(shape, at, rot, mat, interact)` | `shape`: `Cuboid((x, y, z))`, `Sphere(r)`, `UvSphere(r, lon, lat)`, `Cylinder(r, h)`, `Gable(w, d, rise)` |
| `Rod(a, b, radius, mat)`, `Polyline(pts, radius, mat)` | rebar, pipes, wire |
| `Prop(model, at, yaw, scale, collider, push)` | a scanned model: `"bed"` loads `models/bed/bed.gltf`; `collider` adds a footprint box, `push` makes it shovable like the wheelchairs |
| `Point(at, color, intensity, range, shadows, hidden, name)` | point light |
| `Spot(at, look_at, color, intensity, range, inner, outer, shadows, hidden, name)` | spot light, angles in degrees |
| `Node(name, at, rot, interact, children)` | an entity its `children` hang off, in local coordinates (a door on its hinge). Children cannot have colliders |

`interact: (prompt, size, action, at)` makes a `Deco` or `Node` an E-prompt: `size` is the box the
crosshair must hit, centred on `at` (default: the item). `action` is `Message("text")`,
`ToggleLight("light name")` or `Story("OpenShed")` (the names in `validate::STORY_ACTIONS`).

Composition:

| Item | |
|---|---|
| `Group(at, yaw, mirror, repeat, items)` | items under one offset, yaw, mirror (`None`/`X`/`Z`/`XZ`) and `repeat: (count, step)` |
| `Use(prefab, at, yaw, mirror, repeat, name)` | an instance of a prefab |
| `Include(file, at, yaw, mirror, repeat, name)` | another file's items, placed the same way; the path is relative to the including file |

`repeat` makes `count` copies, the k-th shifted by `step * k` in the instance's own frame (before its
yaw and mirror). Mirroring `X` flips x (a left-hand room becomes a right-hand one). A `name` on a
`Use`/`Group`/`Include` prefixes the names inside it: `"ward_3/lamp"`. Light lookups try the
instance's own names first.

## Worked example

`assets/maps/examples/ward.ron`: a room whose origin is its south-west corner, one door on the south wall.

```ron
(
	materials: { "plaster": (color: (0.7, 0.68, 0.6), rough: 0.9, tile: 2) },
	prefabs: {
		"bed": [
			Solid(min: (0, 0, 0), max: (0.9, 0.5, 2.0), mat: "plaster"),
		],
	},
	items: [
		HoledWall(along: X, u: (0, 6), w: (0, 0.2), y: (0, 3), mat: "plaster",
			holes: [(u: (2.5, 3.5), bottom: 0, top: 2.1)]),                 // the door
		Wall(min: (0, 0, 0.2), max: (0.2, 3, 5), mat: "plaster"),
		Wall(min: (5.8, 0, 0.2), max: (6, 3, 5), mat: "plaster"),
		Wall(min: (0, 0, 5), max: (6, 3, 5.2), mat: "plaster"),
		Group(at: (0.5, 0, 0.6), repeat: (count: 4, step: (1.2, 0, 0)), items: [
			Use(prefab: "bed"),
		]),
		Point(name: "lamp", at: (3, 2.8, 2.5), color: (1, 0.9, 0.7), intensity: 200000, range: 8),
	],
)
```

Use it from another file (`examples/wards.ron`), twice, the second turned 180 and mirrored in x (together that flips it north to south, so its door faces the other way):

```ron
(
	items: [
		Include(file: "ward.ron", at: (10, 0, 0), name: "ward_a"),
		Include(file: "ward.ron", at: (30, 0, 6), yaw: 180, mirror: X, name: "ward_b"),
	],
)
```

Try a room on its own with `cargo run --release -- --map assets/maps/examples/wards.ron`, which does just that; it is built like any
level, so give a file you run alone a `spawn` and an `environment`.

## Adding a room to a story map

1. Write `assets/maps/<map>/<room>.ron` (one file per room or area).
2. Rust still builds the story map, so call the loader where the room belongs, as `outside/shed.rs`
   does: `data::build_area(b, &mut host, &data::maps_dir(), "abandoned/shed.ron")`. `Host.lib` maps
   the material names the file may use to the scene's `Mat`s. It returns a `Built` with the named
   entities and colliders for Rust hooks (the shed's door hinge and collider, the axe's mount).
3. Check it: `cargo test --release maps::` (parse and validation tests), then run and look.

## Errors

Every problem names the file (relative to the maps folder), where in it, and the field:

```
test/ground.ron: items[3] Solid "floor": field `mat`: unknown material "gray" (closest: grey)
test.ron: 12:7: Expected comma
```

Syntax errors carry `line:col`; the rest carry an item path (`items[3] Wall "name"`, or
`prefabs["x"][2] Use`). All problems are listed in one go. Nothing panics on bad data; a map with
errors builds nothing and says why.

## What is still Rust

Converted: the whole test level (`test.ron` and `test/*.ron`) and the shed (`abandoned/shed.ron`).
Still built in Rust: the rest of the abandoned map (`src/maps/abandoned/*`: hall, collapse, ceiling,
props, water, decals, lights, windows, wing), the extension (`src/maps/extension/**`, procedural and
seeded), `src/hospital/*`, the rest of `src/outside/*` (forest, grass, debris), the axe model,
and the story wiring (`StoryProps`, the guard graph). Procedural, seeded or story-coupled content stays
in code; hand-placed rooms are the ones to move to data.

Both ports are checked against the Rust they replaced: `golden/test_map.txt` and `golden/shed.txt` are dumps of
what the old code built (every collider, mesh, material, light and interaction) and the tests
`maps::test::tests` and `outside::shed::tests` compare the data path against them.
