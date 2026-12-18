# Light gallery

![Lighting panel and three materials in the gallery](docs/lighting.png)

The Lighting Windows package opens a baked copy of this scene. In an existing project, save your work or switch to Scene B. Use **Ctrl+P**, enter **Light gallery**, then press Enter. That command replaces the active scene with a live copy. Undo restores the previous document. Press **F5** to fly through the room and **Esc** to return.

## Realtime gallery comparison

| Previous Horizon build | Lighting update |
| --- | --- |
| ![Previous gallery](docs/gallery-before.png) | ![Updated gallery](docs/gallery-after.png) |

Both are native CPU viewport renders at 640 x 360, with matching camera and scene. The full [1280 x 720 capture](docs/gallery-realtime.png) shows the wall reflections, contact shadows and filtered beam edges. The offline PNG below uses a separate renderer.

| Windows release measurement | Horizon | Lighting |
| --- | ---: | ---: |
| Baked viewport median | 13.55 ms | 12.49 ms |
| Baked viewport p95 | 14.29 ms | 13.03 ms |
| Bake | 165 ms | 781 ms |
| Compact volume data | 1.31 MiB | 3.23 MiB |
| Host buffers reported for baked frame | 4.74 MiB | 6.57 MiB |

These are single local runs of 31 draws per mode. The comparison includes automatic edge filtering for the new baked view. Timings vary with the hardware and operating system. The background bake cost is separate from the viewport measurement. See [the recorded runs](benchmarks/windows-gallery.txt).

## Compare the lighting

1. Open **Lighting** above the viewport or search for **Lighting panel** with Ctrl+P. Choose **Off** to compare direct light and ambient shading against the indirect solution.
2. Select **Live**. Look at the neutral surfaces beside the ochre and blue walls. Move a lamp or switch between Dawn, Noon, Gold and Night. Wait for the worker time to appear after each edit.
3. Select a lamp before changing **Kelvin**. **Tint** restores the original lamp color. The command palette also accepts `hour 17` and `kelvin 3200`. Valid ranges are 0 to 23 hours and 1000 to 20000 K.
4. Choose **Bake** and leave the scene unchanged until the status confirms completion. Save the document to keep the result. The exported player reads the same scene data. A scene change during a bake discards stale results. Use Live or bake again after edits.
5. Cycle **Edge AA** in Lighting or via Ctrl+P. Auto applies the filter when a GI volume is active. Off and On override this for the current editor session. Filtering runs before selection outlines and editor widgets.
6. For a still image, switch to Perspective, frame the shot, then choose **Path PNG**. Keep the editor open while it writes a 960 x 540 PNG under `project-data/renders/`. The camera uses a fixed 16:9 output, so the framing can differ from a wide viewport.

![CPU path tracing output](docs/gallery-path.png)

## Implementation boundaries

The CPU solver samples 144 diffuse probes on a 6 x 4 x 6 grid. Each stores four RGB spherical harmonic coefficients. Live uses 48 directions per probe and Bake uses 192, with two trace steps each. The editor runs a background update when scene inputs change. Fast changes may leave an older solution visible for a short time.

The first twelve eligible static boxes get six face charts each. The maximum chart edge is 32 texels in Live and 64 in Bake. At least one face must cover 4 square metres. Face-clamped bilinear filtering keeps the charts separate. Bake takes four direct-light samples per texel and Live uses one. Three live or ten baked cosine-distributed rays per texel estimate local occlusion within 1.5 metres. These rays affect the indirect term. These receivers use a nonmetallic, nonemissive matte surface with roughness of at least 0.65. Meshes, texture maps, graphs and special surface lobes are outside this chart path. Thin walls and small rooms can leak light between probes.

Up to four static metallic or clear-coated spheres in scene order receive local reflection captures. The solver traces six faces per sphere, omitting the receiver from the first hit. The interior face resolution is 16 x 16 in Live or 32 x 32 in Bake. Roughness controls the prefilter. A border supplies taps at seams. Movement or a roughness change invalidates that receiver. An older bake loads with analytic reflections until refreshed. Baked surroundings stay static until the next solve.

The ray scene uses visible objects and a CPU bounding volume hierarchy. The triangle budget is 100,000 and the probe bounds are limited to 10 km per axis. Procedural roads, gameplay vehicles and editor overlays are outside this capture. The still renderer uses 16 samples per pixel, up to four trace steps and a spatial denoising pass. Hardware ray tracing, parallax-corrected room probes and production dynamic GI remain open.

## Reproduce the comparison

Run from the repository root in PowerShell.

```powershell
$env:RIDGELINE_GALLERY = 'target/gallery'
cargo test --release --frozen gallery_bake_and_capture -- --nocapture
```

This writes the baked sample, direct and baked 640 x 360 frame buffers, a 1280 x 720 detail frame, a PNG and a timing report. The median and p95 cover 31 CPU scene draws per mode. They exclude editor composition, input, display and the offline PNG job. See [the recorded run](benchmarks/windows-gallery.txt).
