# The party and the trip (easter eggs)

Code: `src/gameplay/party/` (module docs in `mod.rs`). Shader: the `trip` block in `src/render/film/film.wgsl`.

## Mushrooms (the trip)
Three glowing patches in the woods (red caps with white dots; the middle one is the blue, bioluminescent kind):

| patch | where (x, y, z) |
|---|---|
| mossy clearing, east woods | (24, 0, 30) |
| behind the shed, damp by its back wall | (-26.5, 0, 27.5) |
| east tree line | (33, 0, 8) |

Look at one within about 2.4 m and press E. Each patch can be eaten once. The trip eases in over ~8 s and then holds at its peak
until you are caught or die, respawn, go back to the menu, or start a new run; it then eases out over 2 s. More patches while
tripping do not stack. The guard still catches you. Esc pauses as usual.

## The secret ending
A tiny mirror ball glitters beside patch 2, at (-24.5, 0, 29). Press E on it. The picture fades to a dance floor far off the map
(stage centre (3920, 0, -3000)); the guard is held still meanwhile (`Guard::held`) and let go after. The credits roll over the party
(about 78 s), it fades, and you wake up where you were. It never changes the normal endings. Hold E at the table to join in.

## Settings
"Reduce flashing" (default on) caps every full-screen pulse at ~1 Hz and calms the trip's flashing and the party's strobe/floor
changes; with it off nothing goes above 2.5 Hz.

## Testing
`--party-test` saves `shots/party_*.png` (patch, trip onset and peak, the disco room, the table, a wide view, waking) and quits.
