# Light gallery

![Lighting panel and three materials in the gallery](docs/lighting.png)

The Horizon Windows package opens a baked copy of this scene. In an existing project, save your work or switch to Scene B. Use **Ctrl+P**, enter **Light gallery**, then press Enter. That command replaces the active scene with a live copy. Undo restores the previous document. Press **F5** to fly through the room and **Esc** to return.

## Compare the lighting

1. Open **Lighting** above the viewport or search for **Lighting panel** with Ctrl+P. Choose **Off** to compare direct light and ambient shading against the indirect solution.
2. Select **Live**. Look at the neutral surfaces beside the ochre and blue walls. Move a lamp or switch between Dawn, Noon, Gold and Night. Wait for the worker time to appear after each edit.
3. Select a lamp before changing **Kelvin**. **Tint** restores the original lamp color. The command palette also accepts `hour 17` and `kelvin 3200`. Valid ranges are 0 to 23 hours and 1000 to 20000 K.
4. Choose **Bake** and leave the scene unchanged until the status confirms completion. Save the document to keep the result. The exported player reads the same scene data. A scene change during a bake discards stale results. Use Live or bake again after edits.
5. For a still image, switch to Perspective, frame the shot, then choose **Path PNG**. Keep the editor open while it writes a 960 x 540 PNG under `project-data/renders/`. The camera uses a fixed 16:9 output, so the framing can differ from a wide viewport.

![CPU path tracing output](docs/gallery-path.png)

## Implementation boundaries

The CPU solver samples 144 diffuse probes on a 6 x 4 x 6 grid. Each stores four RGB spherical harmonic coefficients. Live uses 48 directions per probe and Bake uses 192, with two trace steps each. The editor runs a background update when scene inputs change. Fast changes may leave an older solution visible for a short time.

The first twelve eligible static boxes get six face charts each. The maximum chart edge is 32 texels in Live and 64 in Bake. At least one face must cover 10 square metres. These receivers use a nonmetallic, nonemissive matte surface with roughness of at least 0.65. Meshes, texture maps, graphs and special surface lobes are outside this chart path. Thin walls and small rooms can leak light between probes.

The ray scene uses visible objects and a CPU bounding volume hierarchy. The triangle budget is 100,000 and the probe bounds are limited to 10 km per axis. Procedural roads, gameplay vehicles and editor overlays are outside this capture. The still renderer uses 16 samples per pixel, up to four trace steps and a spatial denoising pass. Hardware ray tracing, reflection probes and production dynamic GI remain open.

## Reproduce the comparison

Run from the repository root in PowerShell.

```powershell
$env:RIDGELINE_GALLERY = 'target/gallery'
cargo test --release --frozen gallery_bake_and_capture -- --nocapture
```

This writes the baked sample, direct and baked 640 x 360 frame buffers, a PNG and a timing report. The median and p95 cover 31 CPU scene draws per mode. They exclude editor composition, input, display and the offline PNG job. See [the recorded run](benchmarks/windows-gallery.txt).
