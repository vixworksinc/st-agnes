# Z-fighting report

Generated with `sandbox --zfight-scan` (src/render/zfight.rs): every box (24-vertex) and quad (4-vertex)
mesh whose rotation is a multiple of 90 degrees is turned into axis-aligned faces; same-facing faces on
the same plane (within 12 mm) with overlapping area are listed. Faces buried inside another box are
dropped. Full unfiltered output: `docs/zfight-scan.txt` (re-run to refresh; run the game via the quiet wrapper).

## What was found

- 4562 scanned meshes, 1358 overlaps after dropping buried faces.
- 281 are SAME-MATERIAL: world-space UVs make both surfaces draw identical pixels, so they cannot visibly fight.
- Gaps of 4-6 mm (every floor slab vs its 5 mm ceiling/floor lining, e.g. y=4.950 vs 4.954) are deliberate
  lifts; with Bevy's reversed-Z f32 depth they resolve fine out to hundreds of meters. Not a fight.
- Real candidates (gap under 3 mm, different materials): 417. Two kinds:

### 1. Flush overlapping wall boxes with different materials (box vs box, gap 0.0 mm)
Two wall pieces overlap in volume and share an outer face plane, e.g. on every floor at the building
corner x=-12.300 (y 4.60..4.95 slab edge vs a zero-thickness box at x=-12.30, z -8.3..1.3), and the wing's
end wall at z=+-8.300, x -52.3..-51 vs -52.3..-52 (floors 0..4). Fix in data: shrink one box by 1-2 cm
on the shared face (pull it inside), or merge into one box. Zero-thickness boxes (min x == max x) should be deleted.

### 2. Decal quads stacked on the same wall (quad vs quad, gap 0-2 mm)
Lift is 4-6 mm along the normal, derived from the centre position, so two decals on one wall sit 0.1-1.2 mm
apart (largest: x=11.994, y 0.8..3.6 wall band vs tide-line/stain, 7.9 m2). Blended quads do not write
depth, so these only flip draw order. Render side now fixes the order (see below); in data, give each decal
layer its own lift (band 4 mm, stains 6 mm, graffiti 8 mm, mould 10 mm).

## Worst entries (different materials, gap under 3 mm; box vs box first, then quads)

```
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 4.77, -3.50): box [-12.30,4.60,-8.30..-3.50,4.95,8.30] vs box [-12.30,4.60,-8.30..-12.30,4.95,1.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 9.72, -3.50): box [-12.30,9.55,-8.30..-12.30,9.90,1.30] vs box [-12.30,9.55,-8.30..-3.20,9.90,8.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 14.67, -3.50): box [-12.30,14.50,-8.30..-12.30,14.85,1.30] vs box [-12.30,14.50,-8.30..-2.90,14.85,8.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 19.62, -3.50): box [-12.30,19.45,-8.30..-12.30,19.80,1.30] vs box [-12.30,19.45,-8.30..-2.60,19.80,8.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 24.58, -3.50): box [-12.30,24.40,-8.30..-12.30,24.75,1.30] vs box [-12.30,24.40,-8.30..-2.30,24.75,8.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 29.52, -3.50): box [-12.30,29.35,-8.30..-12.30,29.70,1.30] vs box [-12.30,29.35,-8.30..-2.30,29.70,8.30]
x=-12.300 gap 0.0mm area 3.36m2 at (-12.30, 34.47, -3.50): box [-12.30,34.30,-8.30..-12.30,34.65,1.30] vs box [-12.30,34.30,-8.30..-2.30,34.65,8.30]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 36.95, -8.30): box [-52.30,34.65,-8.30..-52.00,39.25,-6.00] vs box [-52.30,34.65,-8.30..-51.00,39.25,-8.00]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 36.95, 8.30): box [-52.30,34.65,8.00..-51.00,39.25,8.30] vs box [-52.30,34.65,6.00..-52.00,39.25,8.30]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 2.30, -8.30): box [-52.30,0.00,-8.30..-52.00,4.60,-6.00] vs box [-52.30,0.00,-8.30..-51.00,4.60,-8.00]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 2.30, 8.30): box [-52.30,0.00,8.00..-51.00,4.60,8.30] vs box [-52.30,0.00,6.00..-52.00,4.60,8.30]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 7.25, -8.30): box [-52.30,4.95,-8.30..-52.00,9.55,-6.00] vs box [-52.30,4.95,-8.30..-51.00,9.55,-8.00]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 7.25, 8.30): box [-52.30,4.95,8.00..-51.00,9.55,8.30] vs box [-52.30,4.95,6.00..-52.00,9.55,8.30]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 12.20, -8.30): box [-52.30,9.90,-8.30..-52.00,14.50,-6.00] vs box [-52.30,9.90,-8.30..-51.00,14.50,-8.00]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 17.15, -8.30): box [-52.30,14.85,-8.30..-52.00,19.45,-6.00] vs box [-52.30,14.85,-8.30..-51.00,19.45,-8.00]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 22.10, -8.30): box [-52.30,19.80,-8.30..-52.00,24.40,-6.00] vs box [-52.30,19.80,-8.30..-51.00,24.40,-8.00]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 27.05, -8.30): box [-52.30,24.75,-8.30..-52.00,29.35,-6.00] vs box [-52.30,24.75,-8.30..-51.00,29.35,-8.00]
z=-8.300 gap 0.0mm area 1.38m2 at (-52.15, 32.00, -8.30): box [-52.30,29.70,-8.30..-52.00,34.30,-6.00] vs box [-52.30,29.70,-8.30..-51.00,34.30,-8.00]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 12.20, 8.30): box [-52.30,9.90,8.00..-51.00,14.50,8.30] vs box [-52.30,9.90,6.00..-52.00,14.50,8.30]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 17.15, 8.30): box [-52.30,14.85,8.00..-51.00,19.45,8.30] vs box [-52.30,14.85,6.00..-52.00,19.45,8.30]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 22.10, 8.30): box [-52.30,19.80,8.00..-51.00,24.40,8.30] vs box [-52.30,19.80,6.00..-52.00,24.40,8.30]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 27.05, 8.30): box [-52.30,24.75,8.00..-51.00,29.35,8.30] vs box [-52.30,24.75,6.00..-52.00,29.35,8.30]
z=8.300 gap 0.0mm area 1.38m2 at (-52.15, 32.00, 8.30): box [-52.30,29.70,8.00..-51.00,34.30,8.30] vs box [-52.30,29.70,6.00..-52.00,34.30,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 36.95, 8.15): box [-52.30,34.65,8.00..-51.00,39.25,8.30] vs box [-52.30,34.65,6.00..-52.00,39.25,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 36.95, -8.15): box [-52.30,34.65,-8.30..-51.00,39.25,-8.00] vs box [-52.30,34.65,-8.30..-52.00,39.25,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 2.30, 8.15): box [-52.30,0.00,8.00..-51.00,4.60,8.30] vs box [-52.30,0.00,6.00..-52.00,4.60,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 2.30, -8.15): box [-52.30,0.00,-8.30..-51.00,4.60,-8.00] vs box [-52.30,0.00,-8.30..-52.00,4.60,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 7.25, 8.15): box [-52.30,4.95,8.00..-51.00,9.55,8.30] vs box [-52.30,4.95,6.00..-52.00,9.55,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 7.25, -8.15): box [-52.30,4.95,-8.30..-51.00,9.55,-8.00] vs box [-52.30,4.95,-8.30..-52.00,9.55,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 12.20, 8.15): box [-52.30,9.90,8.00..-51.00,14.50,8.30] vs box [-52.30,9.90,6.00..-52.00,14.50,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 12.20, -8.15): box [-52.30,9.90,-8.30..-51.00,14.50,-8.00] vs box [-52.30,9.90,-8.30..-52.00,14.50,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 17.15, 8.15): box [-52.30,14.85,8.00..-51.00,19.45,8.30] vs box [-52.30,14.85,6.00..-52.00,19.45,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 17.15, -8.15): box [-52.30,14.85,-8.30..-51.00,19.45,-8.00] vs box [-52.30,14.85,-8.30..-52.00,19.45,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 22.10, 8.15): box [-52.30,19.80,8.00..-51.00,24.40,8.30] vs box [-52.30,19.80,6.00..-52.00,24.40,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 22.10, -8.15): box [-52.30,19.80,-8.30..-51.00,24.40,-8.00] vs box [-52.30,19.80,-8.30..-52.00,24.40,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 27.05, 8.15): box [-52.30,24.75,8.00..-51.00,29.35,8.30] vs box [-52.30,24.75,6.00..-52.00,29.35,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 27.05, -8.15): box [-52.30,24.75,-8.30..-51.00,29.35,-8.00] vs box [-52.30,24.75,-8.30..-52.00,29.35,-6.00]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 32.00, 8.15): box [-52.30,29.70,8.00..-51.00,34.30,8.30] vs box [-52.30,29.70,6.00..-52.00,34.30,8.30]
x=-52.300 gap 0.0mm area 1.38m2 at (-52.30, 32.00, -8.15): box [-52.30,29.70,-8.30..-51.00,34.30,-8.00] vs box [-52.30,29.70,-8.30..-52.00,34.30,-6.00]
x=-15.200 gap 0.0mm area 0.99m2 at (-15.20, 12.38, 4.00): box [-15.20,9.90,1.30..-15.00,14.85,4.10] vs box [-15.20,9.90,3.90..-12.30,14.85,4.10]
x=-15.200 gap 0.0mm area 0.99m2 at (-15.20, 17.32, 4.00): box [-15.20,14.85,1.30..-15.00,19.80,4.10] vs box [-15.20,14.85,3.90..-12.30,19.80,4.10]
x=-15.200 gap 0.0mm area 0.99m2 at (-15.20, 22.27, 4.00): box [-15.20,19.80,1.30..-15.00,24.75,4.10] vs box [-15.20,19.80,3.90..-12.30,24.75,4.10]
x=-15.200 gap 0.0mm area 0.99m2 at (-15.20, 27.23, 4.00): box [-15.20,24.75,1.30..-15.00,29.70,4.10] vs box [-15.20,24.75,3.90..-12.30,29.70,4.10]
z=4.100 gap 0.0mm area 0.99m2 at (-15.10, 12.38, 4.10): box [-15.20,9.90,1.30..-15.00,14.85,4.10] vs box [-15.20,9.90,3.90..-12.30,14.85,4.10]
z=4.100 gap 0.0mm area 0.99m2 at (-15.10, 17.32, 4.10): box [-15.20,14.85,1.30..-15.00,19.80,4.10] vs box [-15.20,14.85,3.90..-12.30,19.80,4.10]

x=11.994 gap 0.0mm area 7.91m2 at (11.99, 2.00, 4.20): quad [11.99,1.14,1.90..11.99,2.86,6.50] vs quad [11.99,0.80,-0.85..11.99,3.60,8.00]
z=-7.995 gap 0.9mm area 4.86m2 at (-9.00, 1.85, -8.00): quad [-12.00,0.80,-8.00..-6.15,3.60,-8.00] vs quad [-10.80,1.17,-7.99..-7.20,2.53,-7.99]
x=-11.995 gap 0.9mm area 4.52m2 at (-11.99, 1.39, 5.90): quad [-11.99,0.51,4.00..-11.99,1.99,7.80] vs quad [-11.99,0.80,1.20..-11.99,3.60,8.00]
z=-7.995 gap 0.5mm area 4.32m2 at (-3.80, 1.40, -8.00): quad [-5.85,0.80,-8.00..-1.60,3.60,-8.00] vs quad [-5.60,0.60,-7.99..-2.00,2.00,-7.99]
x=11.994 gap 0.6mm area 3.84m2 at (11.99, 1.60, -4.50): quad [11.99,1.00,-6.10..11.99,2.20,-2.90] vs quad [11.99,0.80,-8.00..11.99,3.60,-1.15]
z=-7.995 gap 0.9mm area 3.36m2 at (3.20, 1.90, -8.00): quad [1.60,0.80,-8.00..4.85,3.60,-8.00] vs quad [1.70,1.34,-7.99..4.70,2.46,-7.99]
y=34.290 gap 0.0mm area 2.89m2 at (-20.55, 34.29, 2.92): quad [-21.68,34.29,1.82..-19.71,34.29,3.78] vs quad [-21.38,34.29,2.05..-18.88,34.29,4.56]
x=11.995 gap 0.1mm area 2.40m2 at (11.99, 2.50, -6.00): quad [11.99,0.80,-8.00..11.99,3.60,-1.15] vs quad [11.99,1.50,-6.60..11.99,3.50,-5.40]
x=-11.995 gap 0.4mm area 2.16m2 at (-11.99, 1.40, 6.00): quad [-11.99,0.51,4.00..-11.99,1.99,7.80] vs quad [-11.99,0.95,4.80..-11.99,1.85,7.20]
x=-11.994 gap 0.5mm area 2.16m2 at (-11.99, 1.40, 6.00): quad [-11.99,0.95,4.80..-11.99,1.85,7.20] vs quad [-11.99,0.80,1.20..-11.99,3.60,8.00]
x=11.994 gap 1.2mm area 2.05m2 at (11.99, 1.14, 1.50): quad [11.99,0.80,-0.85..11.99,3.60,8.00] vs quad [12.00,0.31,0.00..12.00,1.48,3.00]
z=-7.995 gap 0.5mm area 1.94m2 at (8.00, 2.50, -7.99): quad [7.46,1.60,-7.99..8.54,3.40,-7.99] vs quad [5.15,0.80,-7.99..12.00,3.60,-7.99]
x=-11.995 gap 0.1mm area 1.73m2 at (-12.00, 2.60, -5.00): quad [-12.00,0.80,-8.00..-12.00,3.60,-2.15] vs quad [-12.00,1.75,-5.51..-12.00,3.45,-4.49]
x=11.994 gap 0.3mm area 1.54m2 at (11.99, 2.60, 6.50): quad [11.99,0.80,-0.85..11.99,3.60,8.00] vs quad [11.99,1.80,6.02..11.99,3.40,6.98]
z=-7.995 gap 0.5mm area 1.54m2 at (-11.00, 2.60, -8.00): quad [-12.00,0.80,-8.00..-6.15,3.60,-8.00] vs quad [-11.48,1.80,-7.99..-10.52,3.40,-7.99]
z=-7.995 gap 0.1mm area 1.18m2 at (-4.00, 2.70, -8.00): quad [-5.85,0.80,-8.00..-1.60,3.60,-8.00] vs quad [-4.42,2.00,-7.99..-3.58,3.40,-7.99]
z=-7.996 gap 0.7mm area 1.02m2 at (11.40, 0.33, -8.00): quad [10.80,-0.10,-8.00..12.20,1.30,-8.00] vs quad [5.15,-0.35,-7.99..12.00,0.75,-7.99]
z=-7.994 gap 0.1mm area 0.95m2 at (5.67, 3.15, -7.99): quad [5.00,2.70,-7.99..6.20,3.90,-7.99] vs quad [5.15,0.80,-7.99..12.00,3.60,-7.99]
x=11.994 gap 1.1mm area 0.93m2 at (11.99, 0.32, -7.45): quad [11.99,-0.10,-8.10..11.99,1.10,-6.90] vs quad [12.00,-0.35,-8.00..12.00,0.75,-1.15]
y=29.340 gap 0.0mm area 0.89m2 at (-47.21, 29.34, -7.23): quad [-47.65,29.34,-7.74..-45.61,29.34,-5.71] vs quad [-48.00,29.34,-7.95..-46.78,29.34,-6.73]
x=5.155 gap 1.0mm area 0.88m2 at (5.15, 0.35, -7.20): quad [5.15,-0.05,-7.75..5.15,1.05,-6.65] vs quad [5.16,-0.35,-8.00..5.16,0.75,-1.15]
x=-35.020 gap 0.5mm area 0.88m2 at (-35.02, 27.60, -0.25): quad [-35.02,27.35,-1.14..-35.02,27.85,0.64] vs box [-35.02,27.35,-1.15..-35.00,27.85,0.65]
x=-34.980 gap 0.5mm area 0.88m2 at (-34.98, 27.60, -0.25): box [-35.00,27.35,-1.15..-34.98,27.85,0.65] vs quad [-34.98,27.35,-1.14..-34.98,27.85,0.64]
x=-19.520 gap 0.5mm area 0.88m2 at (-19.52, 27.60, -0.25): quad [-19.52,27.35,-1.14..-19.52,27.85,0.64] vs box [-19.52,27.35,-1.15..-19.50,27.85,0.65]
x=-19.480 gap 0.5mm area 0.88m2 at (-19.48, 27.60, -0.25): box [-19.50,27.35,-1.15..-19.48,27.85,0.65] vs quad [-19.48,27.35,-1.14..-19.48,27.85,0.64]
```

## Render-level changes made

- Camera: near 0.05 m, `far` is ignored by Bevy's infinite reversed-Z projection, so depth precision was
  not the cause; the viewmodel camera (near 0.01, far 5, own layer) is separate. Left unchanged.
- `order_decals` (src/render/zfight.rs): blended, lit 4-vertex quads get a distinct per-material
  `depth_bias` (sort bias only) so stacked decals keep a fixed draw order instead of flipping with the camera.
- Film/parallax/facade passes were checked: none rewrites depth. VFX are additive (order-independent).
- StandardMaterial.depth_bias does not offset the depth test in Bevy 0.16; a true per-pipeline bias needs
  an ExtendedMaterial `specialize`, not done (the 4-6 mm lifts already resolve in f32 depth).

## Data fixes applied (second pass)

Candidates (gap under 3 mm, different material) 417 -> 179 (`--zfight-scan`). Done:
- Slab pieces with zero width (a hole touching the slab edge) are skipped in `maps/data/build.rs`.
- Wing end walls: the long walls' corner boxes at x -52.3..-52 are gone (`facades.ron`); the hall block's east
  corner boxes duplicated the south/north ones (`hall_block.ron`); lift shaft's south wall starts at x -15 (`wing_core.ron`).
- Ground-floor hall: west/east walls stop at the inside faces z = +-8, the north/south walls own the corners.
- Decals: one layer each, 3.5 mm apart (`geometry.rs::layer`: streak 7.5, tide 11, mould 14.5, stain 18, graffiti 21.5,
  big art 25, tags 28.5 mm); the wall dado is 4 mm proud so every decal clears it. Sign boards sit 4.5 mm behind their panel.
- Left: furniture/room plaques in `extension/rooms` (being ported), basement and lift-car details, same-layer decal overlaps.
- A true depth-test bias was not added: it needs ExtendedMaterial for every decal material (all are StandardMaterial,
  shared with the film/parallax passes), too invasive; the layered lifts remove the need.
