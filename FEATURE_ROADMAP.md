# Ridgeline feature roadmap

[All 345 requests](FEATURE_BACKLOG.csv) | [Versioned delivery plan](DEVELOPMENT_PLAN.md) | [Lighting guide](LIGHTING.md) | [Planet flight and terrain plan](PLANET.md)

This expansion tracks 17 categories. Filter by **Work item** to count 342 distinct tasks. Cloud shadows, traced reflections and traced shadows each appear twice. Every original entry retains its own source ID. The 82 partial tasks have code references and limited scope. The other 260 are planned. An implementation needs a recorded acceptance run before it can move to Done. A partial task can be useful today without completing an entire rendering technique.

## Order of work

Waves describe a proposed engineering order. They do not assign these features to release 0.16. Research options such as competing GI methods and upscalers need side-by-side measurements before a production choice. Keep the CPU fallback and existing scene compatibility tests throughout.

| Wave | Deliverable | Prerequisite | Decision to advance |
| --- | --- | --- | --- |
| 1 | Repeatable performance captures and GPU resource lifetime tracking | Existing CPU and D3D11 baselines | Use identical replays, frame budgets, resource peaks and attributable timing for each pass. |
| 2 | Shared material, geometry and world data | Wave 1 measurements | Establish UVs, tangents, asset IDs, LODs, instance batches and streaming boundaries. Validate scene round trips. |
| 3 | Lighting and camera pipeline | Wave 2 geometry and materials | Compare direct, baked and changing lights. Preserve linear depth, HDR color and motion before temporal AA and reconstruction. |
| 4 | Reflections, sky, water and vegetation | Stable depth, lighting and history | Combine effects in one district. Test fallback paths, scene transitions, wind, weather and light coherence. |
| 5 | Playable character, interactions and sound | Stable scene IDs and fixed simulation | Use Neon Courier to check character, vehicle, effects, camera and audio together. This work can proceed alongside waves 3 and 4. |
| 6 | Advanced ray tracing and hardware-specific alternatives | Profiling, supported GPU backend and reference images | Compare feature cost and failure modes with CPU reference images. Ship only tested hardware paths with a supported fallback. |

## Next lighting work

1. Measure light leaks across thin walls in the gallery. Add per-probe visibility, invalid-probe rejection and partial updates. Keep the reference bake and pin the lighting snapshot during comparisons.
2. Add UV chart generation, padding and mip tests for imported meshes. Move large maps to referenced build assets and validate missing-data recovery.
3. Add a linear HDR render target, per-pixel normals and depth in a shared pass. Compare tiled and clustered direct lighting against the current sixteen-lamp path.
4. Extend sphere captures to room probes with parallax correction. Evaluate HDR environments, screen-space occlusion and temporal history. Measure disocclusion, bright moving objects and off-screen sources independently.
5. Compare alternative GI and shadow algorithms under the same budgets. Keep platform-specific extensions behind capability checks.

## Acceptance matrix

The CSV has stable IDs, source links, partial capability notes, priority waves and a check for each entry. Counts below include repeated requests so each category matches the input.

| Category | Entries | Partial | Acceptance scene or check |
| --- | ---: | ---: | --- |
| Lighting | 42 | 19 | Use the gallery at 06, 12, 17 and 22 hours. Move an occluder, switch off the key and check the neutral wall for bounce. Record update latency, frame time and probe memory. |
| Shadows & Occlusion | 23 | 11 | Sweep a grazing sun across thin walls and both cascade edges. Measure acne, missing contact, seams, penumbra width and GPU time at two resolutions. |
| Reflections | 13 | 6 | Move past copper, glass and rough metal. Include a mirror with an off-screen object. Compare fallback transitions, energy and ghosting to a reference. |
| Ray Tracing & Path Tracing | 15 | 7 | Compare accelerated intersections with brute force including near-parallel and large-coordinate rays. Check repeatability, noise, convergence, time and memory at fixed resolution. |
| Materials & Surfaces | 44 | 14 | Author a swatch grid, save and reopen it, then export a player. Compare linear response at grazing angles, texture orientation and seams on CPU and GPU. |
| Geometry & Detail | 27 | 4 | Traverse a dense district in both directions. Capture visibility correctness, silhouette error, popping, residency, uploads and frame-time tails. |
| Atmosphere & Sky | 20 | 1 | Run dawn, noon, dusk, rain and night from street and aerial cameras. Match sky to ground light and check horizon continuity, temporal stability and cost. |
| Water | 12 | 1 | Cross the surface and approach a shallow shoreline. Verify depth, intersections, reflection continuity, wave speed and stable playback at two frame rates. |
| Foliage & Nature | 16 | 2 | Regenerate a seeded hillside, cross it on foot and in a vehicle. Compare placement, coverage, wind phase, LOD transitions and draw cost. |
| Post-Processing & Camera | 27 | 4 | Capture an exposure chart, bright windows and moving foreground at fixed settings. Check highlight roll-off, clipping, focus transitions and repeatable output. |
| Anti-Aliasing & Upscaling | 13 | 2 | Replay a thin fence and crossing traffic at 50, 75 and 100 percent scale. Check edges, history rejection, HUD sharpness, latency and ID picking. |
| Animation & Characters | 24 | 1 | Import a rig, traverse stairs and a slope, turn, jump and enter a car. Measure sliding and joint errors on two body types and during save and reload. |
| VFX & Physics | 15 | 2 | Replay a collision at 30, 60 and 144 display frames per second. Check fixed-step events, lifetime, determinism where applicable, peak resource use and cleanup. |
| Game Feel | 14 | 3 | Replay the same input sequence in Neon Courier across three refresh rates. Measure response windows, recovery and camera comfort. Verify reduced-motion options. |
| Audio | 12 | 0 | Walk between outdoors and an enclosed room, then drive past a source. Verify localization, transitions, voice limits, device loss and silent fallback. |
| World Building | 17 | 5 | Cross a district boundary, unload, revisit and reload a save. Verify stable identities, persistence, no gaps and route readability in day and night captures. |
| Performance | 11 | 2 | Use fixed cameras and repeatable input. Record p50, p95 and p99 CPU and GPU times, upload bandwidth and peak memory. Compare cold and warm runs with identical settings. |

## How to track delivery

Keep IDs stable and use the shared work item for duplicates. For an implemented feature, record source, sample scene, reproducible test and known limitations. Include build identifier, hardware, driver, platform, resolution, quality, capture and frame-time distribution with measurements. Check editor and exported player on Windows and Linux before a cross-platform release claim. A source reference identifies the implementation to inspect.
