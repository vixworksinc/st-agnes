# Sandbox

First-person urban-exploration game in Rust + [Bevy 0.16](https://bevyengine.org). Native Windows window, no browser.

## The story

You're an urban explorer at St. Agnes, an abandoned four-storey hospital deep in the woods.
Somewhere in its rooms are archive cabinets. Find them, photograph the files inside, and get out without the guard hearing you.

1. You start outside, a short walk from the front door. It's chained, padlocked and alarmed: forcing it gets you caught.
2. Search around the back. There's an axe in the shed.
3. Break a ground-floor window with it (E) and climb in.
4. The ground-floor stairs have collapsed under rubble. Get into the stuck lift at the east end of the wing corridor, push open the roof hatch (E), climb through it (E), and climb the service ladder (W/S) up the shaft. At the first floor, E climbs out onto the landing. The ladder is torn away above that, so the stairs take you to the floors beyond.
5. Six green filing cabinets are hidden in random rooms on the upper floors (never the ground floor). E opens the drawer; E again takes out the file. Then raise your phone (K) and click to photograph it.
6. Photograph all six. The moment you step out of the room with the last one, the guard is there in the corridor. Run: he follows exactly the way you go, down the stairs, the shaft and out of the window, a little slower than your sprint. Stop, and he has you. Make it into the woods and you've won.

**Cameras.** Six CCTV cameras pan back and forth, one at an end of each upper corridor and one in a corner of each upper hall. Stay in one's view for about a second and its light goes red, it beeps, and the guard comes straight to where you were standing. Time your way past them, or get to the **security office** on floor 2 (the north room off the corridor, its door near the stairs) and shut them all down from the panel under the monitors.

**Vents.** Three to a floor, low in the upper corridors' walls. E to crawl in, E to climb out. In there he can't see you, unless he watched you go in.

**Minimap.** Bottom left: the plan of the floor you're on, the cameras and their view cones (blocked by walls), the vents (cyan), the security office, and you.

The guard starts on the third floor and never comes down to the ground floor. He patrols with a torch that dies about once a minute; he then walks to his station on the first floor for batteries. He's quick to notice you: faster up close, in his beam, with your own torch on, or if you're moving. Once he spots you he runs at you. If he reaches you, he tackles you and the camera hits the floor. Break his line of sight and he heads for where you were going, then searches the rooms around it. Pausing freezes him.

**Noise.** Walking is silent. Everything else carries: sprinting, landing a jump, opening a drawer, the phone's shutter, breaking glass. If he hears it, he heads for the general area, not straight to you.

**Homemade firecrackers.** You carry 4. Select them (scroll or 3) and click to set one at your feet. Once at least one is set, G sets them all off. The bang pulls him toward it for a while.

## Sound

The ambient track (`assets/audio/ambience.mp3`) loops for the whole game; pausing never stops it. When the guard spots you and comes for you, `assets/audio/chase.mp3` comes in over the top and the ambience ducks; out of his sight it fades out within a second. When he jumps you after the last file, and when he catches you, `assets/audio/jumpscare.mp3` plays, the track cuts, and it starts again from the top. Both are built into the executable. Recorded effects live in `assets/audio/sfx/` and are built in too: your footsteps (indoor and grass, looping while you walk), splashes in puddles and the flooded back room, the guard's walkie every 30-50 seconds (the close take when he's within 12 m on your floor, otherwise the far take), the flickering strip lights, smashing the window to get in, the cameras shutting down, prying the lift doors, forcing the lift hatch, and the police siren at the end. Their loudness is set by the constants at the top of `src/audio.rs`. Every other sound (the guard's boots, glass, drawers, paper, the shutter, firecrackers) is synthesised at start-up in `src/audio.rs`. Every sound is its own player, so effects play over each other and over the music; none of them stop or duck the ambience. The guard's sounds are panned toward him, fade with distance, and are muffled through floors.

## The camcorder

The game is the tape. You see it through a late-90s camcorder: grain, scanlines, a rolling tracking band, head-switching noise along the bottom, colour fringing, and the viewfinder's REC light, counter, battery and date. It is a real post-process pass (`src/render/film/`) with a film camera and an eye model (night vision, grain, lens fringing, flare); the VHS part tears and wobbles the picture itself, and goes berserk when the guard is onto you and when the tape ends. Turn it off with Camcorder effects in Settings, or run with `--clean` (no VHS; the lens and the eye stay).

## Settings

The game boots fullscreen. Esc opens the pause menu, and Settings there changes: display (fullscreen / windowed), VSync, motion blur (off / low / medium / high: per-pixel motion-vector blur like RSMB), depth of field, field of view, mouse sensitivity, and master / music / effects volume. and the camcorder effects. They're saved to `%APPDATA%\\StAgnes\\settings.txt`.

Restarting (R after a run, or Restart in the pause menu) rebuilds the world in the same window; the opening scene isn't replayed. `--restart-test` restarts twice and logs entity counts, to check nothing piles up.

## Run

```
cargo run --release
```

or double-click `play.cmd`. The first build takes a few minutes; later ones are quick.

| Flag | |
|---|---|
| (none) | The story: outside the abandoned building, at night under a moon and stars |
| `--test` | The grey night-time test level (data: `assets/maps/test.ron`) |
| `--map <file.ron>` | Any map file, built like the test level, rebuilt when it changes (see `docs/maps.md`) |
| `--shots` | Fly through set viewpoints, save `shots/N.png`, quit (for checking the look) |
| `--tackle-test` | Get tackled in a ward, save `shots/tackle_N.png` of the fall and the end card, quit |
| `--clean` | No camcorder effects |
| `--ambush-test` | Spring the final ambush, sprint, then stop; logs the gap, saves `shots/ambush_N.png` |
| `--power-test` | A bot plays all five power-box minigames in turn, logs the result, saves `shots/power_N_*.png` |

e.g. `cargo run --release -- --test`

## Controls

| Key | Action |
|---|---|
| Click | Lock mouse / start |
| W A S D | Move |
| Mouse | Look |
| Shift | Sprint |
| Space | Jump |
| C / Left Ctrl | Crouch |
| F | Flashlight on/off |
| E | Interact: break a window, open a drawer, take the file, the lift hatch and ladder |
| Scroll / 1 2 3 | Flashlight, phone, homemade firecrackers |
| K | Phone camera |
| Click | Take the photo / set a firecracker |
| G | Set off your firecrackers (only once one is set) |
| W / S on the ladder | Climb up / down |
| R | Restart (on the end screen) |
| [ ] | Mouse sensitivity |
| Esc | Pause menu: Resume, Settings, Restart, Quit |

## Code map

| File | What's in it |
|---|---|
| `src/main.rs` | App setup, mouse lock, sensitivity |
| `src/player.rs` | Movement, jumping, crouching, collision, head bob |
| `src/viewmodel.rs` | The flashlight model (knurled, chrome, glass, reflector), its own camera and reflections, sway/bob, the spotlight |
| `src/body.rs` | Your full body, invisible to you, casting your shadow |
| `src/envmap.rs` | The reflection environment for the flashlight |
| `src/story.rs` | Objectives, axe, windows, alarmed door, photos, caught / escaped screens |
| `src/guard.rs` | The security guard: waypoints, patrol, torch batteries, vision |
| `src/outside.rs` | Ground, grass, the spruce forest, the shed and axe |
| `src/sky.rs` + `src/sky.wgsl` | Sky, sun disk, raymarched volumetric clouds |
| `src/photo.rs` | Loads the photo-scanned textures and your graffiti images |
| `src/maps/extension.rs` | Upper floors, the west wing, stairs, rooms, the guard's routes |
| `src/world.rs` | Colliders, map switch, `Builder` (`wall`, `piece`, `rod`, `slope_z`...) |
| `src/maps/abandoned.rs` | The abandoned building: layout, ceiling, flood, rubble, props, decals, sun, fog, dust, drips |
| `src/maps/test.rs` | Grey test level |
| `src/textures.rs` | Generated textures: tiles, graffiti, stains, mould, bark, and fallbacks if a photo set is missing |
| `src/shots.rs` | `--shots` screenshot tour |
| `src/interact.rs` | Look-at + E interactions (`Interactable` component, `Action` enum) |
| `src/hud.rs` | Crosshair, prompt, message box, FPS, pause screen |

## Adding story

Put an `Interactable` on any entity in the world. To add new kinds of story beats
(open a door, start a dialogue, set a flag), add a variant to `Action` in
`src/interact.rs` and handle it in its `match`.

## Textures and graffiti

Surfaces use CC0 photo-scanned sets from [Poly Haven](https://polyhaven.com) in `assets/textures/`. The bare concrete (`cement_spoiled`, `concrete_vintage`, `concrete_grunge`, `concrete_moss`) was made from your own photos with `examples/make_texture_set.rs`, which makes a photo tile and derives normal, roughness/AO and height maps; the height map gives the pits and cracks real depth (parallax). Inside, the shader in `src/antitile.wgsl` breaks up the repeat: each wall reads its texture at two random offsets and cross-fades them in big world-space patches, with large light and dark variation and grime along the bottom of the walls. Make another with `cargo run --release --example make_texture_set -- photo.jpg name [size] [depth]`. Drop your own PNG/JPG graffiti into `assets/graffiti/` and it goes on the walls (see the README there).

## Scanned models and textures

Furniture and clutter in the upper floors (`assets/models/`) and most surface
textures (`assets/textures/`) are photo scans from [Poly Haven](https://polyhaven.com),
released CC0 (free for any use, no credit required). `examples/contact_sheet.rs`
tiles texture sets into one image for a quick look:
`cargo run --release --example contact_sheet -- shots/sheet.png set1 set2 ...`
