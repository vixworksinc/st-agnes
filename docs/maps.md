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

`base: "raw"` starts a material from one the game supplies (a scanned surface) and repaints it: `color`, `alpha` and
`rough` replace the original's (`keep_rough: true` keeps its roughness), the texture and normal map stay, so paint comes out grimy,
not clean. `metallic`, `emissive`, `reflectance` and `blend` replace the original's only when given. After a build,
`Built::mats` holds every material by name, so Rust can paint with the map's.

## Items

Solid things (they add a collider):

| Item | Fields |
|---|---|
| `Solid(min, max, mat)` | a box, plain cuboid UVs |
| `Wall(min, max, mat)` | a box, texture in world space so neighbours line up |
| `Invisible(min, max)` | a collider only |
| `Slope(x: (x0, x1), z_low, z_high, y_low, y_high)` | walkable ramp of thin invisible steps (collider only; draw it with a `Deco`) |
| `Stairs(min, max, dir: X/NegX/Z/NegZ, count, mat)` | steps filling the footprint, rising along `dir` from `min.y` to `max.y` |
| `SplitWall(along: X/Z, min, max, neg, pos)` | a wall box cut in half through its thickness, `neg` material on the lower half, `pos` on the higher: painted inside, bare outside. `along: X` cuts at the middle of z |
| `HoledWall(along: X/Z, u: (a, b), w: (a, b), y: (a, b), holes: [(u: (a, b), bottom, top)], mat)` | a wall with doors and windows; `bottom`/`top` are heights above `y.0` |
| `Slab(x, z, y, hole: (x0, z0, x1, z1), mat)` | floor or ceiling with an optional rectangular hole |
| `Prop(.., collider: (half: (x, z), height))` | see below |

Visual only:

| Item | Fields |
|---|---|
| `Piece(at, size, rot, mat, uv)` | a box with any rotation `rot: (x, y, z)` degrees, texture in its own space |
| `Deco(shape, at, rot, mat, interact)` | `shape`: `Cuboid((x, y, z))`, `Sphere(r)`, `UvSphere(r, lon, lat)`, `Cylinder(r, h)`, `Prism(r, h, sides)`, `Quad(w, h)`, `Disc(r, segments)`, `Triangle(a, b, c)`, `Gable(w, d, rise)`; optional `scale: (x, y, z)` |
| `Rod(a, b, radius, mat)`, `Polyline(pts, radius, mat)` | rebar, pipes, wire |
| `Text(text, at, px, depth, mat, skip, tilt)` | block letters made of little bars, on a wall facing -Z (the hospital's name and signs). `at` is the text's centre, `px` one font pixel (a letter is 5 by 7 of them, 6 apart), `skip: [i]` letters that fell off, `tilt: {i: degrees}` letters hanging off one fixing. Letters `A C E G H I L M N O P R S T Y .` |
| `Part(model, mesh, material, primitive, shadow, at, rot, scale)` | one mesh of a model file (`models/<model>/<model>.gltf`, mesh and material by index; `primitive` picks one of a mesh's materials, default 0; `shadow: false` for thin things) on its own, for models assembled by hand: a car's body and wheels, the modular duct and pipe kits. Use `Prop` for a whole model |
| `Mark(tag, at, yaw, size)` | builds nothing; records a labelled spot for Rust (`Built::marks`), carried through the placement it is in. The hospital's `vehicle` marks keep the vegetation off the cars |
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

## Named numbers (constants)

RON has no variables, so a pass over the text runs before it is parsed (`src/maps/data/consts.rs`).
Define numbers once in a file's comments and use them anywhere in it:

```ron
//@from consts.ron                 // take the constants of another file (path relative to this one)
//@const LEVEL = 4.95              // meters; later constants may use earlier ones
//@const H     = LEVEL - 0.35      // a trailing // comment is fine
(
	items: [
		Wall(min: (0, $LEVEL, 0), max: (1, $(LEVEL * 2 - 0.35), 3), mat: "raw"),   // $NAME or $(expression)
	],
)
```

Expressions take `+ - * /`, unary minus, parentheses, numbers and constants. Lines stay where they
are, so syntax errors still name the right line; a bad constant names its file and line. A file sees the
constants it defines and those of the files it `//@from`s, and nothing else. The extension keeps its
dimensions (`LEVEL`, `CORR`, `DOOR_H`, ...) in `assets/maps/extension/consts.ron`.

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

`Quad` and `Disc` are flat in the XY plane (turn one with `rot: (-90, 0, 0)` to lie it down, facing up), have
tangents (for water and puddles with a normal map) and stretch to ovals with `scale`. `Cylinder` has tangents too.
`Triangle` takes its three corners in the item's own space (glass shards).

## What is still Rust

Converted: the whole test level (`test.ron` and `test/*.ron`), the shed (`abandoned/shed.ron`) and the
abandoned building's hall (`assets/maps/abandoned.ron` with one file per room or feature under
`assets/maps/abandoned/`, built by `src/maps/abandoned/data.rs`): slab, walls, partitions, doors, roof, columns,
the office, back room, storage, the collapse, ceiling fixtures, ducts, puddles, water. `abandoned/dims.ron` holds the
building's named dimensions (`//@from dims.ron`) and lists the material names the game supplies.
The extension's shell (`assets/maps/extension.ron` and `extension/*.ron`, built by `src/maps/extension/structure.rs`) is
data too: floor and roof slabs, the wing's and the hall block's outer walls as rows of window bays, corridor
walls with their doors and vents, room dividers, lift shaft walls and the switchback stairs with handrails. One file
per floor, each written with y = 0 at its own slab top and placed `LEVEL` apart; `extension/consts.ron` holds the
dimensions. `extension/golden/structure.txt` is the Rust's dump (`src/maps/extension/golden/`), and
`extension::structure_tests` compares the solid space and the rods against it.
The extension's corridor services (the air duct and pipes under each corridor ceiling, wall lamps, payphone, fuse boxes, the
hall blocks' round duct, the air-conditioners outside: `extension/services.ron`), the crawl-in vents' ducts and frames
(`extension/vents.ron`) and the wing's chained front doors (`extension/front_doors.ron`) are data as well.
`extension/golden/full.txt` is a dump of everything `extension::build` made (with a fixed seed: colliders, meshes, scene props,
kit pieces, guard graph, signs, vents), taken from the Rust before these moved; `extension::full_tests` compares it
(`GEN_GOLDEN=1` rewrites it). Not yet moved, because the furnishing draws from one seeded stream and each item's place depends on what
came before: the rooms and furniture (`rooms/*`), window glass and boards, the lift, the basement, the dress (litter, stains), signs,
the vents' grilles and the corridor's strip lights and extinguishers.
Still built in Rust: what is random or animated in the abandoned map (`src/maps/abandoned/*`: rubble, litter, paint
flakes, ceiling tiles and rails, the south windows' dressing and breakable panes, the roll-up door's slats and chain,
graffiti, drips and floating debris, lights, fog and dust), the rest of the extension (`src/maps/extension/**`: rooms and furniture,
window glass and boards, vents, the lift, the basement, services, signs, the rims of the slab holes; procedural and
seeded), the axe model,
and the story wiring (`StoryProps`, the guard graph). Procedural, seeded or story-coupled content stays
in code; hand-placed rooms are the ones to move to data.

The outside and the hospital's exterior are data too (`outside/outside.ron`, `hospital/hospital.ron`, one file per
feature): the ground slabs and the edge of the world, cinder blocks, road signs, street lamps, guard rail, the wreck;
the name across the front, the ambulance bay, car park concrete and bay lines, lamp posts, signs, the dead cars and the
two ambulances with their tyres. What had been drawn from the random numbers there (which way a door swung, where the
rust is) is written out as a fixed layout. What stays random is still placed by Rust (`src/outside/{forest,ground,debris}.rs`,
`src/hospital/carpark.rs`, the road's surface, skid marks, reflector posts and litter), but its numbers are data:
`outside/scatter.ron` (forest, logs, leaf litter, bare earth, debris: counts, areas, spacing, keep-out circles, the lists of
heaps, stumps and vents) and `hospital/scatter.ron` (cracks, potholes, chunks). A missing or broken scatter file logs an error
and that scatter is skipped. The road's centre line (control points in `road.rs`), the shed's story hooks and `signs.rs` (the
sign texture; where signs hang is the extension's) are Rust. Positions read off the road's curve (lamps, signs, the guard
rail, the wreck) are written as numbers, so they do not follow if the road is moved.

Golden checks for these: `golden/hospital.txt`, `golden/outside_static.txt`, `golden/outside_scatter.txt` were dumped from the
Rust that came before (`GEN_GOLDEN=1 cargo test --release golden` rewrites them), and `hospital::tests`, `outside::tests`
compare the data path against them (a dump of every mesh with its world transform and every collider, sorted, so how
things are nested does not matter).

A `Group`, `Use` or `Include` that turns moves what is in it and turns the visual items (`Deco`, `Piece`, `Part`, `Prop`)
with it: an item's own `rot` or `yaw` is its turn inside the placement, and the placement's yaw is composed on top (an item
with no `rot` in a group turned 90 comes out turned 90). Mirroring flips the item's own turn first, then the placement's
yaw goes on top. (This used to conjugate the item's rotation by the turn, which left it unturned; no map in the repository
depended on that, and `maps::data::build::tests::a_turned_placement_turns_what_is_in_it` pins the rule.)

Both ports are checked against the Rust they replaced: `golden/test_map.txt`, `golden/shed.txt` and `golden/abandoned.txt` are dumps of
what the old code built (every collider, mesh, material, light and interaction) and the tests
`maps::test::tests`, `outside::shed::tests` and `maps::abandoned::equiv` compare the data path against them (the building's
comparison ignores spawn order, since the data files group things by room, and builds the data together with the Rust
that remains, from the same random seed, so it also proves the random parts did not move).

## Car park visuals

Car park visuals live in `src/render/textures/carpark.rs` (the baked asphalt sheet: bay lines, numbers,
disabled bays, arrows, hatching, cracks, potholes, puddles, crumbling edge; layout constants at its top) and
`src/hospital/carpark_dress.rs` (sheet mesh, kerbs, wheel stops, booth, barrier, bollards, drains, signs,
trolley, extra cars, litter, weeds; nothing there collides). `assets/maps/hospital/car_park.ron` no longer has
the bay lines or hatching: they are in the texture. The old Rust cracks, potholes and heaved chunks
(`hospital/carpark.rs`) now lie under the sheet (1 cm above the pour) except the chunks, which poke through.
