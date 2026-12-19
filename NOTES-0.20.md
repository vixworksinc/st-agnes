# Bevy 0.20 port: where it stands (branch bevy-0.20)

Done:
- The whole game compiles on 0.20 (see the commits on this branch).
- glTF parts load their StandardMaterial from `#MaterialN/std` (0.20 stores a GltfMaterial at `#MaterialN`).
- 0.20 dropped naga_oil, so `#import` WGSL is gone: antitile, facade, parallax, rain and sky are
  now `.wesl` (`import ...;`, `@if(X) {}`, `@group(3)`), loaded as `embedded://st_agnes/<name>.wesl`.
- Mall with torch rendered right before the shader conversion (screenshot matched 0.17).

To do:
1. `cargo build --release`, run `--mall --shots` windowed and silent, check the log for shader errors
   (the WESL conversion has not been run yet).
2. Compare the hospital, school, mall, title, settings, customize and tackle scenes with main (0.17).
3. `cargo test --release`: only the 5 known failures should remain.
4. Check the frame rate with `--fps`.
5. Merge to main, push, run publish.cmd, confirm the release tag.
