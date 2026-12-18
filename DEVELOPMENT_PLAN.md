# Ridgeline Engine development plan

**18 December 2026 | 0.16.0 Windows follow-up | Native Rust | Windows and Linux**

**Next action (0.8.1-2)** — Check [Native checks](https://github.com/baptistschopfhauser/Ridgeline-Engine/actions/workflows/native.yml) on the same commit for Windows and Ubuntu. If there is no run, dispatch the workflow on main. Record the run URL and download both reports.

[Backlog](DEVELOPMENT_BACKLOG.csv) · [Test instructions](CHECKPOINT.md) · [Recovery](BASELINE.md) · [CPU measurements](benchmarks/windows-rc1.txt)

## [0.16.0 Windows follow-up](RELEASE.md)

The Windows CPU editor and exported player have a separate stable build. D3D11 remains experimental. The cross-platform reliability and GPU reviews remain open.

## Lighting follow-up

- [x] Interpolate linear lighting across sphere triangles, filter lightmaps within each box face, shade visible ground and verify CPU/D3D11 coverage. [Renderer](RENDERER.md)
- [x] Capture the local surroundings for static coated and metallic spheres. Test emitter visibility, owner exclusion, invalid data, movement and older volume loading. [Implementation](src/reflections.rs)
- [x] Add short-range indirect occlusion, edge filtering and a repeatable [gallery comparison](LIGHTING.md). Verify unchanged object IDs with the filter disabled.
- [ ] Extend the reference shots to moving occluders, thin walls and multiple distances. Check stability across the sphere detail threshold, automatic resolution changes and Linux.

## Horizon follow-up

- [x] [Editor](docs/editor.png) with custom icons, tool shortcuts, responsive toolbar, outliner name and ID filter, independent content search and footer notifications. Verified toolbar bounds at 12 widths from 920 to 1320 pixels on Windows.
- [x] [Planet flight](PLANET.md) in a separate editor view. Full-scale radius, four altitude presets, great-circle travel, procedural shading, cached detail rendering and scene preservation.
- [x] [Light gallery](LIGHTING.md) with live and baked diffuse probes, limited box lightmaps and a CPU path-traced PNG export.
- [ ] Complete the [next terrain steps](PLANET.md) before attempting a real-world playable region. Verify native Linux rendering and controls.
- [ ] Follow the [graphics and simulation roadmap](FEATURE_ROADMAP.md) for the full feature request list.

## 0.8.1 checklist at a glance

**Three of four implementation tasks are complete. Release approval is still open.** This historical checklist tracks RC1. The source audit covered commit 14f7a1a. [Windows rerun and test names](benchmarks/windows-audit.txt)

- [x] **0.8.1-1** Recovery archives, Git baseline and offline build instructions.
- [ ] **0.8.1-2** CI and native platform verification. The local Windows run passed. Hosted jobs and hardware runner readiness remain unverified.
- [x] **0.8.1-3** Scene fixtures, private copy, exact save round trips and invalid input checks.
- [x] **0.8.1-4** Repeatable CPU benchmark, allocation counters, panic logging and report collection.
- [ ] **0.8.1-G** Release approval. Confirm visible keyboard workflows, native Linux and cross-platform captures before tagging.

The full checklist below separates tests that passed locally from implementation verified by reading the code. Each checked item describes only the scope named. A configured job does not establish a successful run. An unchecked item can mean either missing implementation or missing evidence.

## Release status

| Milestone | Verified work | What still blocks acceptance |
| --- | --- | --- |
| 0.8.1 — Reliability | Restored the 0.8 baseline, built offline and passed 49 Windows checks, including a private scene copy and standalone startup. | Hosted CI results, native Linux testing and matching interactive checks on both systems. |
| 0.9 — GPU rendering | The CPU backend accepts scene snapshots and reports timings. Windows F8 switching and GPU color and picking comparisons pass. | Native GPU presentation, DX12 and Vulkan, cross-platform visual parity and recovery tests. |
| 0.10 — Workspace | Two independent scene documents, Ctrl+P asset search, a live top inset, resizable panels and a floating Windows session window. | General docking, physical monitor changes and DPI verification. |
| 0.11 - Kernel | Parent links, schema checks, simulation, cancellation and static systems. | Full ECS, workspace separation and leak measurement. |
| 0.12 - Materials | [Material Lab](docs/materials.png), direct lights and [GPU timings](benchmarks/windows-012.txt). | Shadow qualification, per-pixel normal maps, general reflection volumes, Forward+ and deferred comparison. |
| 0.13 - Viewport | Six views, orbit, triangle sweeps, camera paths, locking and group edits. | DPI, clipped picking and shader cost measurements. |
| 0.14 - Physics | [Meridian Bay](docs/bay.png), fixed-step replay and box playground. | Character slopes, suspension, general bodies and Rapier comparison. |
| 0.15 - Assets | Favorites, source recovery, failed refresh protection and bulk fixture. | Large assets, dependency graphs and format coverage. |
| 0.16 - Graph | [Four presets](docs/graph.png), live texture bake, persistence and source generation. | WGSL compilation, shader diagnostics and advanced shading. |

The Windows Lighting build passed 140 tests, up from 79 at the original 0.16 tag. See [the follow-up checks](FOLLOWUP.md) for subsequent changes. The individual checks below describe the shipped subset. Passing a fixture review does not complete the other tasks in that milestone.

Git records v0.8.0 at b91941f, RC1 work at 12ed03f and the README at b155481. The local origin/main reference pointed to b155481 at review time.

## Next sprint — qualify 0.8.1

| Order | Work | Evidence to keep |
| --- | --- | --- |
| 1 | Review both CI jobs. Reproduce the first failing command locally if either fails. | Commit SHA, run URL, logs, benchmark report and packaged sample per OS. |
| 2 | On Windows and a real Linux desktop, open separate copies of the 0.8 scene. Move an object, undo, save, reopen, press F5 and Esc, export and launch the player. | OS, toolchain, before and after transforms, captures and player exit status. Keep private assets and logs out of Git. |
| 3 | Run the Demo and City Run camera paths at 100% and 75%. Compare against the RC1 report below. | CPU, GPU, driver, resolution, scale, median, p95 and memory. Record changes in hardware before comparing results. |
| 4 | Verify the Monday hardware job has trusted runners and an interactive display. | Runner labels, schedule and run link. The existing job measures the CPU backend even on a GPU host. |
| 5 | Review 0.8.1-G. Fix regressions and repeat failed checks before tagging. | Record the decision, owner and evidence in the backlog. Leave the gate blocked if evidence is missing. |

## Windows RC1 reference (original run)

The benchmark renders at 1480 × 720 before scaling. It uses one warmup, 64 samples and a repeatable camera path. The [audit rerun](benchmarks/windows-audit.txt) is stored separately so the original figures remain available. These times exclude window presentation and cannot establish displayed FPS.

| Scene | Scale | Median | p95 |
| --- | ---: | ---: | ---: |
| Demo, 26 objects | 100% | 9.33 ms | 9.96 ms |
| Demo, 26 objects | 75% | 5.29 ms | 5.91 ms |
| City Run, 260 objects | 100% | 12.67 ms | 15.43 ms |
| City Run, 260 objects | 75% | 7.37 ms | 8.39 ms |

## After acceptance — first GPU delivery

1. Retain the renderer presentation interface. Keep an explicit CPU recovery option and verify that it still opens existing scenes.
2. On a connected branch, resolve wgpu and a native surface prototype. Record adapter names, features and failure diagnostics on Windows DX12 and Linux Vulkan.
3. Render a textured mesh with depth, then the road and the complete demo. Compare UV orientation, camera projections and selection IDs with CPU captures.
4. Test resize, minimize, DPI changes, stale picks after a scene switch, shader reload and device loss. Run City Run in both editor and player.
5. Compare frame times and memory at fixed resolution. Keep the CPU renderer as default until the 0.9 acceptance review. Use the same scene fixtures for the 0.10 docking prototype.

## Reading the backlog

The 113 rows cover 21 milestones, including acceptance reviews. At this checkpoint, 12 rows are done, 33 are in progress, 2 are blocked and 66 are planned. Work packages vary in size, so row counts do not measure percentage completion.

The CSV is the working queue. Maintain stable IDs and update status, evidence and notes together. Independent checks and prototypes can proceed early. Close a milestone only after all its dependencies and its separate acceptance review pass.

### Baseline commands from the project root

```sh
rustc -Vv
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --release --frozen -- --include-ignored
cargo test --release --frozen measure_editor -- --ignored --nocapture
cargo build --release --frozen
```

Skip the fetch step when using the vendored offline archive. Run native window tests in a graphical session. Use the existing offline bundle or populate the dependency cache first. Run performance tests separately from other tests and builds. Run the resulting native executable with --smoke, then exercise a real visible window.

## Milestones

### 0.8.1 · Protect the working editor

- [x] **0.8.1-1** Freeze a copy of 0.8 and create a Git baseline. Back up projects and assets separately. Record the Rust toolchain, lockfile, release build and offline dependency procedure. [Evidence](BASELINE.md)
  - [x] Freeze the engine, current assets and private project in separate archives.
  - [x] Verify all five entries in SHA256SUMS against the backup files.
  - [x] Verify the Git recovery bundle and tag v0.8.0 at b91941f.
  - [x] Document Rust, Cargo, the lockfile, release build and offline restore procedure.
- [ ] **0.8.1-2** *In progress* — Add Windows and Linux CI for formatting, Clippy, tests, native startup and standalone packaging. Run Linux on X11 or XWayland and schedule physical GPU tests. [Evidence](.github/workflows/native.yml)
  - [x] Define Windows and Ubuntu jobs with locked dependencies, formatting, Clippy, release builds and tests.
  - [x] Add the Linux Xvfb launch path and archive logs, captures and a player package.
  - [x] Run formatting, strict Clippy and the release build locally on Windows.
  - [x] Run all 49 Windows checks, start the native editor and launch the exported player.
  - [x] Configure the conditional Monday hardware schedule.
  - [ ] Record a green hosted Windows run and its commit SHA.
  - [ ] Record the matching Ubuntu run, including X11 startup and player launch.
  - [ ] Verify trusted hardware runners and the opt-in variable. Retain the first scheduled report. The job currently benchmarks the CPU.
- [x] **0.8.1-3** Create fixtures for Blank, Demo, City Run, a user scene copy, malformed imports and missing assets. Record selected IDs, transforms, thumbnails and expected save data. [Evidence](src/baseline.rs)
  - [x] Round-trip Blank, Demo and City Run with 0, 26 and 260 objects.
  - [x] Check object IDs, positions, undo and scene restoration after Play.
  - [x] Generate and hash six starter thumbnails. Record serialized scenes.
  - [x] Run the opt-in private 0.8 project test with RIDGELINE_TEST_COPY set.
  - [x] Reject missing references and malformed OBJ, GLB, FBX and PNG inputs.
- [x] **0.8.1-4** Record repeatable camera paths, fixed seeds and benchmark settings. Add crash logs, memory counters and a benchmark report to CI. [Evidence](benchmarks/windows-audit.txt)
  - [x] Use the same deterministic yaw sequence at 100% and 75% scale with 64 samples after warmup. No random seed is needed.
  - [x] Report median and p95 CPU times for both scenes and record buffer and asset bytes.
  - [x] Install the Rust panic hook and keep diagnostic logs outside the repository.
  - [x] Generate benchmark.txt with the CI driver and configure artifact collection.

- [ ] **0.8.1-G** *Blocked* - Release review. Both native builds load a copied 0.8 project. Save, reopen, undo, F5, Esc and exported player pass without touching the original. Store baseline captures. [Evidence](benchmarks/windows-audit.txt)
  - [x] On Windows, validate a restored copy, save and reopen the scene, exercise undo and Play state restoration.
  - [x] Export the copied game, launch its player and verify the source copy hashes remain unchanged.
  - [x] Generate the six Windows reference captures.
  - [ ] Verify the actual F5 and Esc keyboard sequence in a visible Windows session. Action-level tests alone do not prove this.
  - [ ] Repeat the copied-project workflow on native Linux, including Save, Undo, F5, Esc and player launch.
  - [ ] Archive both platform capture sets, compare them and link both CI reports before tagging.

### 0.9 · GPU viewport and player

- [x] **0.9-1** Define a renderer interface with scene snapshots, camera, resize, picking and timing. Keep the CPU renderer selectable for comparison and recovery. [Evidence](src/viewport.rs)
  - [x] Pass immutable scene, library, camera, selected object and output dimensions to the CPU backend.
  - [x] Test scaled picking after resize and report elapsed time and buffer allocation.
  - [x] Present the main viewport and inset through Renderer, with scaled overlay regions matching the pick coordinates.
  - [x] Switch via F8 and test CPU recovery on workload overflow.
  - [x] Force and verify fallback after GPU initialization failure.
- [ ] **0.9-2** *Blocked* — Prototype wgpu and WGSL on native windows. Prove DirectX 12 on Windows and Vulkan on Linux. Test winit before replacing platform event loops. [Evidence](Cargo.toml)
  - [ ] Resolve wgpu and winit in a connected checkout with locked dependencies.
  - [ ] Create a WGSL test surface on Windows DX12 and Linux Vulkan.
  - [ ] Record adapter, DPI, minimize, resize and device recovery results.
- [ ] **0.9-3** *In progress* - Implement vertex and index buffers, depth testing, texture sampling, camera uniforms, ground, road, selection IDs, outlines and gizmo overlays. [Evidence](src/render.rs)
  - [x] Compare textured editor and Play frames against CPU colors and picking IDs.
  - [ ] Verify indexed geometry and camera uniforms.
  - [x] Compare Windows CPU and D3D11 composited views and sampled IDs on Demo and City Run with all three gizmos at 100%, 75% and 50%. [Evidence](src/windows.rs)
  - [ ] Draw the ground and road natively on the GPU.
- [ ] **0.9-4** *In progress* - Add GPU resource ownership, asynchronous staging, shader cache and hot reload. Introduce a render graph, compute pass, GPU timestamps and device recovery. [Evidence](src/viewport.rs)
  - [x] Pack color and picking into four bytes per pixel for up to 255 draw IDs. Verify wide fallback and report readback in the profiler.
  - [x] Reuse GPU buffers and dispatch a tiled compute shader.
  - [x] Simulate repeated device loss, compare CPU pixels and picks, and bound automatic restart attempts.
  - [ ] Track GPU resource lifetimes and asynchronous uploads.
  - [x] Cache HLSL bytecode by source digest and explicitly reload it. Reject compile errors without replacing the active shader. [Evidence](src/d3d.rs)
  - [ ] Validate physical device loss and recovery.

- [ ] **0.9-G** Release review. Demo and City Run run in editor and player on both backends. Compare screenshots and picks at three scales. Exercise resize, minimize, device failure and CPU fallback.

  - [x] Windows CPU build checked with a copied project, save recovery, player export, resize, minimize and automated F5/Esc window messages.
  - [ ] Repeat on Linux and verify GPU presentation and real driver resets before cross-platform approval.

### 0.10 · Native editor workspace

- [ ] **0.10-1** Prototype egui and docking against the GPU viewport. Validate input capture, text editing, high DPI and multiple monitors before committing. [Evidence](src/ui.rs)
  - [ ] Prototype docking with a live GPU viewport.
  - [ ] Test pointer capture, focused text input, keyboard navigation and multiple display scales.
- [ ] **0.10-2** *In progress* — Build dockable, resizable and floating Outliner, Inspector, Content Browser, Console, Timeline shell and viewport panels. Persist and reset workspaces. [Evidence](src/workspace.rs)
  - [x] Resize the Outliner and asset tray. Persist, clamp and reset their dimensions.
  - [x] Resize Inspector, float Console and edit Timeline on Windows, dock again and persist placement.
  - [ ] Allow arbitrary rearrangement and floating of the remaining panels.
  - [ ] Restore a saved layout after disconnecting a monitor.
- [ ] **0.10-3** *In progress* — Add tabs for multiple scenes and viewports, fullscreen, command palette, global search, key bindings, context menus, tooltips and notifications. [Evidence](src/ui.rs)
  - [x] Pick objects in a second live orthographic viewport. [Evidence](src/ui.rs)
  - [x] Expand the viewport with F11 and return to the workspace.
  - [x] Search commands and scene objects with Ctrl+P. Keep text input separate from transform shortcuts.
  - [x] Save two independent scene tabs with separate cameras, selection and undo state.
  - [x] Recenter and zoom independently in the inset. [Evidence](src/inspect.rs)
  - [x] Search assets, preview the selected result and navigate with arrow keys.
  - [x] Remap transform keys, add an Outliner menu, tooltips and notifications. [Evidence](src/workspace.rs)
- [ ] **0.10-4** *In progress* — Design original branding, icons, splash and loading progress, light and dark themes, UI scaling, preferences and project settings. [Evidence](src/windows.rs)
  - [x] Show Ridgeline branding in the window and toolbar.
  - [ ] Complete icons, splash, loading progress and themes.
  - [ ] Verify persisted settings, preferences and 125-200% UI scaling.

- [ ] **0.10-G** Release review. Move a panel across displays, restart and restore it. Edit two scenes independently. Typing in a field never moves an object. Test keyboard navigation and 125–200% scaling.

  - [x] Verify separate scene files and restore the floating tools after a Windows restart.
  - [ ] Verify on physical displays at 125-200% scaling.

### 0.11 · Engine modules and ECS

- [ ] **0.11-1** *In progress* - Split a Cargo workspace into core, platform, assets, renderer, runtime, editor and tools. Keep editor dependencies out of the player.
  - [x] Extract workspace kernel for entity lookup, parent ordering and static system scheduling. [Evidence](crates/kernel/src/lib.rs)
  - [ ] Split platform, assets, renderer, runtime, editor and player dependencies.
- [ ] **0.11-2** *In progress* - Evaluate bevy_ecs and glam. Map stable object IDs to entities, components and transform hierarchies. Version scene schemas and write reversible migrations. [Evidence](src/lib.rs)
  - [x] Preserve object IDs and transforms through scene serialization.
  - [x] Validate hierarchy IDs and propagate translation and yaw in Play. Test lossless schema migration and reject destructive downgrade. [Evidence](src/runtime.rs)
  - [x] Apply parent translation, all three rotation axes and component scale in Play and editor transforms. Check cycles, protected descendants, undo, nested motion and singular rotations. [Evidence](src/hierarchy.rs)
  - [ ] Evaluate bevy_ecs and glam. Compare transform storage and update costs.
- [ ] **0.11-3** *In progress* - Add fixed and variable schedules, events, jobs, async loading, cancellation, memory tracking and resource budgets. Profile before adding custom allocators. [Evidence](src/runtime.rs)
  - [x] Run gameplay at a fixed step with interpolated display poses.
  - [x] Deliver pickup IDs each tick and support cancellation between asset files with a bounded cache. [Evidence](src/runtime.rs)
  - [x] Report baked texture bytes and per-frame bake counts. Check 129 resident entries across scenes, with 128 active material graphs and one from a previous scene. [Evidence](src/render.rs)
  - [ ] General job orchestration, display systems and broader memory reports.
- [ ] **0.11-4** *In progress* - Define plugin manifests, dependency resolution, configuration and module loading. Start with statically registered Rust plugins. Isolate reloadable code behind a versioned boundary.
  - [x] Check static plugin API, dependency order and refusal to unload required systems. [Evidence](crates/kernel/src/lib.rs)
  - [ ] External manifests, configuration and a reloadable module boundary.

- [ ] **0.11-G** *In progress* - Release review. Round-trip 0.8 scenes with identical IDs. Run a headless simulation, unload a plugin safely, cancel loads and verify no leaked handles after 100 scene changes.
  - [x] Measure Windows process handles across 1,000 scene cycles. [Evidence](src/soak.rs)
  - [x] Run copied project, 600 headless steps, plugin unload, cancellation and 100 runtime replacements. [Evidence](src/baseline.rs)
  - [ ] Complete platform qualification.

### 0.12 · PBR and direct lighting

- [ ] **0.12-1** *In progress* - Establish world units, tangent space, linear color, sRGB inputs, HDR targets, tone mapping and exposure.
  - [x] Use metre units, linear RGB lighting, sRGB conversion, exposure and tone mapping. [Evidence](src/lighting.rs)
  - [ ] Tangent space, persistent HDR target and output validation.
- [ ] **0.12-2** *In progress* - Implement base color, roughness, metallic, normals, AO, emission, alpha modes, texture samplers and material instances.
  - [x] Sample tangent-space normal textures per triangle and export their dependencies. [Evidence](src/render.rs)
  - [x] Edit per-object PBR parameters, sphere geometry, AO, emission, texture wrapping and alpha masking. [Evidence](src/ui.rs)
  - [ ] Per-pixel normal maps, filtered sampling and shared material instances.
- [ ] **0.12-3** *In progress* - Add directional, point, spot and area lights, image-based lighting, reflection probes, dynamic and cascaded shadows, contact shadows and ambient occlusion.
  - [x] Render sun, point, spot and four-sample area lighting, analytic sky and ground contacts. [Evidence](src/lighting.rs)
  - [x] Rasterize and blend two directional depth maps for the ground and PBR triangles. Test moving objects and budget fallback. [Evidence](src/shadows.rs)
  - [x] Test first-order diffuse probes, matte box charts and editable time and lamp temperature in the [gallery](LIGHTING.md).
  - [x] Filtered box lighting, local ambient occlusion and up to four sphere captures. [Comparison](LIGHTING.md)
  - [ ] HDR environment maps, parallax-corrected reflection volumes, local light shadow maps, per-pixel receivers and scene-wide AO.
- [ ] **0.12-4** Build a Forward+ path. Prototype deferred lighting against the same test scenes and document the cost of each path.

- [ ] **0.12-G** *In progress* - Release review. Capture a material sphere grid and indoor and outdoor lighting tests. Moving lights update correctly, shadow seams stay within agreed visual tolerances and GPU times are recorded.
  - [x] Capture sphere grid, indoor and outdoor frames. Verify moving lights, CPU/GPU parity and hardware dispatch times. [Evidence](benchmarks/windows-012.txt)
  - [ ] Define shadow seam thresholds and finish renderer and platform reviews.

### 0.13 · Precise viewport editing

- [x] **0.13-1** Preserve Q move, W scale, E rotate, R reset and free flight. Add adjustable sensitivity, acceleration, orbit, camera collision and cinematic movement. [Evidence](src/flight.rs)
  - [x] Test optional acceleration, coasting and camera sweeps against scene boxes. [Evidence](src/flight.rs)
  - [x] Orbit selection and persist four camera sensitivity settings. [Evidence](src/flight.rs)
  - [x] Keep free flight, eye clearance and Q/W/E/R tool handling. Test input isolation.
  - [x] Check orbit collision, mesh sweeps and camera paths. [Evidence](src/sweep.rs)
- [x] **0.13-2** Add top, bottom, front, back and side views, perspective and orthographic alignment, local and world space, custom pivots and planar handles. [Evidence](src/ui.rs)
  - [x] Move on local or world axes and planar handles. Pin a normalized pivot during scale and rotation drags. [Evidence](src/widget.rs)
  - [x] Align six orthographic views from the command palette. [Evidence](src/workspace.rs)
  - [x] Switch between perspective and orthographic projection.
- [x] **0.13-3** Add multi-select, box and lasso selection, groups, parenting, layers, collections, locking, visibility, isolation and Alt-drag duplication.
  - [x] Select visible IDs by rectangle or lasso. Persist eight layer and group slots and named collections. Test Alt-drag duplication and one-step undo. [Evidence](src/selection.rs)
  - [x] Mark objects for batch edits, lock, hide, isolate and restore. [Evidence](src/main.rs)
  - [x] Move a parent branch on X with one undo. [Evidence](src/main.rs)
- [ ] **0.13-4** *In progress* - Add grid, angle, scale, vertex and surface snapping, alignment, wireframe, unlit, collision, normal and shader cost views. [Evidence](src/input.rs)
  - [x] Snap pivot to vertices and drop to triangles. Test unlit, wireframe, face normals and estimated shader cost without changing picks. [Evidence](src/render.rs)
  - [x] Snap down to box surfaces, align marked objects by axis and inspect collision boxes. [Evidence](src/collision.rs)
  - [x] Snap ring rotation in 15-degree increments with Shift.
  - [ ] Measure actual shader cost and display shading normals.

- [ ] **0.13-G** *In progress* - Release review. Transform 100 parented objects and undo in one operation. Check picking under DPI scaling and clipped geometry. Locked and hidden objects remain unchanged.
  - [x] Test protected edits and hidden picking. [Evidence](src/baseline.rs)
  - [x] Test one-step undo for a 100-object hierarchy. [Evidence](src/baseline.rs)

### 0.14 · Physics and controllers

- [ ] **0.14-1** *In progress* - Evaluate Rapier 3D against the existing vehicle. Establish units, fixed stepping, interpolation, collision layers, materials, gravity, friction and restitution. [Evidence](src/runtime.rs)
  - [x] Filter vertical box contacts by collision group and support configurable restitution. [Evidence](src/runtime.rs)
  - [x] Apply 9.81 m/s squared gravity at 60 Hz to root boxes. [Evidence](src/runtime.rs)
  - [x] Test fixed-step motion interpolation, angle wrap and pause.
  - [ ] Compare Rapier with current physics and define units, material properties and layers.
- [ ] **0.14-2** *In progress* - Add static, dynamic and kinematic bodies, box, sphere, capsule, hull and mesh shapes, continuous detection, ray and shape queries.
  - [x] Sweep vertical boxes against rotated and tilted boxes with separating axes. [Evidence](src/support.rs)
  - [x] Cast ray segments and padded sweeps against yaw-oriented boxes. [Evidence](src/collision.rs)
  - [x] Stop vertical drops at the ground or an axis-aligned support. [Evidence](src/runtime.rs)
- [ ] **0.14-3** *In progress* - Build character movement, slopes, steps, triggers, joints and constraints. Add a vehicle with suspension, tire grip and braking. [Evidence](src/lib.rs)
  - [x] Walk, sprint and jump in Neon Courier. Enter and exit a vehicle and trigger deliveries. [Evidence](src/courier.rs)
  - [x] Drive a 12-gate circuit with braking, boost, handbrake and recovery. [Evidence](src/bay.rs)
  - [x] Test vehicle braking and reduced off-road grip.
  - [ ] Implement suspension, character movement, slopes, triggers and joints.
- [ ] **0.14-4** *In progress* - Add collision debug drawing and a physics playground. Schedule ragdolls with skeletons and cloth, soft bodies and fracture with advanced effects.
  - [x] Display solid and nonblocking object proxies in different colors. [Evidence](src/render.rs)
  - [x] Launch the Physics playground from Ctrl+P. [Evidence](src/runtime.rs)

- [x] **0.14-G** Release review. Run repeatable drop, stack, tunnel, slope and braking tests at 30, 60 and 144 render FPS. Verify equivalent simulation outcomes within defined tolerances.
  - [x] At 30, 60 and 144 simulated frame rates compare stack, fast impact, slope contact, bounce and vehicle braking. Require equal final states and slope error under 1e-8 metres. [Evidence](src/runtime.rs)
  - [x] Replay stacks and driving at 30, 60 and 144 FPS and test a fast vertical drop. [Evidence](src/runtime.rs)

### 0.15 · Production asset pipeline

- [ ] **0.15-1** *In progress* - Introduce stable UUIDs, dependency graphs, import settings, source hashes and derived data caches. Migrate content references without breaking saved scenes. [Evidence](src/assets.rs)
  - [x] Store checksummed decoded content on disk and validate it before reuse. [Evidence](src/derived.rs)
  - [x] Reuse unchanged decoded assets and thumbnails across rescans by hash and format. [Evidence](src/assets.rs)
  - [x] Hash source assets and check referenced assets during export.
  - [ ] Introduce UUIDs, dependency graphs, import settings and large asset caching.
- [ ] **0.15-2** *In progress* - Build folder trees, drag and drop on both platforms, tags, favorites, collections, filters, thumbnails, previews, batch edits and reference browsing. [Evidence](src/inspect.rs)
  - [x] Save favorites by content hash and filter the browser. [Evidence](src/workspace.rs)
  - [x] Display thumbnails, filtered asset results and interactive previews. Windows supports Explorer drops.
  - [ ] Complete cross-platform drops, folders, collections, tags, batch operations and reference browsing.
- [ ] **0.15-3** *In progress* - Implement background import, automatic reimport, duplicate detection, validation, relinking and atomic cache updates. Keep the last good asset on failure. [Evidence](src/catalog.rs)
  - [x] Atomically replace cache entries and recover a previous mesh after a malformed import and restart. [Evidence](src/derived.rs)
  - [x] Check background polling, duplicate counts, selective relinking and failed refresh rollback. [Evidence](src/catalog.rs)
  - [x] Keep the live library when a refresh fails. [Evidence](src/baseline.rs)
  - [x] Detect changed source files and test explicit relinking.
  - [x] Restore verified missing sources above the decoded cache threshold. [Evidence](src/derived.rs)
  - [ ] Resolve cross-project dependencies and files beyond the import limit.
- [ ] **0.15-4** Run the format work packages below. Add compression, mip generation, GPU-ready texture cooking and asynchronous uploads.
- [ ] **0.15-X1 · Static and animated assets** *In progress* - Harden OBJ, glTF and GLB for multiple meshes, materials, transforms and attributes. Expand FBX beyond the first mesh. Add STL and test coordinate, scale and winding conversion. Complete skeletons and animation with 0.18. **Verify** Compare known fixtures for bounds, material count, hierarchy, joints and clip duration. [Evidence](src/assets.rs)
  - [x] Test OBJ UVs and relative indices, FBX arrays, indexed GLB and both STL representations.
  - [ ] Cover full scenes, multi-mesh materials, rigging, clip import and coordinate conversion.
- [ ] **0.15-X2 · Scene interchange** Add USD and USDZ composition and Alembic geometry caches. Spike library licensing and platform support before choosing a Rust implementation or an explicitly approved separate converter. **Verify** Document the supported subset and reject unsupported data explicitly. Validate nested transforms and animated samples.
- [ ] **0.15-X3 · Textures and media** *In progress* - Test PNG, JPG, TGA, EXR, HDR, DDS, KTX2 and TIFF for color space, alpha, mipmaps and precision. Register WAV, OGG, FLAC, MP4, WebM, TTF and OTF. Finish playback in 0.22 and 0.25. **Verify** Round-trip a fixture per format to the player. Check duration, glyph coverage or image reference as appropriate. [Evidence](src/assets.rs)
  - [x] Test PNG validation, BMP rows, TGA decoding and baseline JPEG.
  - [ ] Complete high-dynamic-range, compressed texture, audio, video and font fixtures.

- [x] **0.15-G** Release review. Import a 1,000-asset fixture, rename a folder, reimport one texture and rebuild from an empty cache. Verify only dependents change and invalid files produce actionable diagnostics.
  - [x] Rename 999 meshes and one texture together, change one texture, reuse 999 entries, compare cold previews and identify malformed input. Test texture dependents in src/catalog.rs. [Evidence](src/assets.rs)

### 0.16 · Material graph

- [x] **0.16-1** Create reusable node canvas, typed ports, connection rules, selection, zoom, undo, graph serialization and versioning.
  - [x] Select and move nodes, pan, zoom, drag typed links and undo connections. Persist graph data. Card positions are session-only. [Evidence](src/nodes.rs)
  - [x] Wire up to 32 typed nodes using text, with validation, persistence and undo. [Evidence](src/graph.rs)
  - [x] Save typed graph connections, change output, zoom and undo. [Evidence](src/graph.rs)
- [ ] **0.16-2** *In progress* - Compile a material graph to WGSL. Add live previews, instance parameters, shader errors mapped to nodes and a last-good shader.
  - [x] Bake a live preview and generate WGSL function source. [Evidence](src/graph.rs)
- [ ] **0.16-3** *In progress* - Implement UV transforms, procedural textures, noise, layers, decals, terrain blending, water, parallax, displacement and custom shader nodes.
  - [x] Rotate and offset UVs and bake a wave mask. [Evidence](src/graph.rs)
  - [ ] Add decals, terrain blending, water simulation, parallax, displacement and custom nodes.
  - [x] Build nested color mixes with multiple procedural masks. [Evidence](src/graph.rs)
  - [x] Apply UV scale, noise, bands, checker and color blending. [Evidence](src/graph.rs)
- [ ] **0.16-4** *In progress* - Add refraction, subsurface scattering, clear coat and anisotropy with quality tiers. Measure variant counts and cache compilation results.
  - [x] Add environment refraction, thin backlighting, area light tiers and graph metrics. [Evidence](src/lighting.rs)
  - [ ] Add scene refraction, full subsurface scattering and compiled shader cache metrics.
  - [x] Enable clear coat and anisotropic highlights independently. [Evidence](src/lighting.rs)

- [x] **0.16-G** Release review. Author wet asphalt, painted metal, glass and foliage in the graph. Reopen, edit and export them. A broken graph must leave the previous preview usable.
  - [x] Reopen, edit and export all four presets. Compare baked previews before and after rejecting an invalid connection. [Evidence](src/baseline.rs)
  - [x] Exercise preset edits, invalid graph rejection and scene export. [Evidence](src/baseline.rs)

### 0.17 · Gameplay programming and visual scripts

- [ ] **0.17-1** Expose a documented Rust component API, project templates, action mapping, events, timers, code diagnostics and VS Code tasks.
- [ ] **0.17-2** Reuse the graph canvas for execution pins, typed data, variables, functions, events, branches, loops, macros, reusable graphs and custom nodes.
- [ ] **0.17-3** Implement validation, compilation, script bindings, execution limits, hot reload, breakpoints, variable watches and execution highlighting.
- [ ] **0.17-4** Build a pickup and moving gate twice, once in Rust and once in a graph. Expose both through the same component interface.

- [ ] **0.17-G** Release review. Replay the same inputs through both versions. Verify equivalent events and state. A runaway graph stops with a diagnostic and an unsaved scene survives reload.

### 0.18 · Characters and animation

- [ ] **0.18-1** Add skeletal import, skeleton editing, GPU skinning, animation clips, morph targets, preview and compression.
- [ ] **0.18-2** Build keyframes, timeline, blend spaces, state machines, animation graphs, transitions, root motion and event tracks.
- [ ] **0.18-3** Add retargeting, control rigs, procedural animation, foot placement, full-body IK, facial animation and physics ragdolls.
- [ ] **0.18-4** Build a motion matching database, query visualization and performance controls. Compare with the state machine fallback.

- [ ] **0.18-G** Release review. Retarget a walk and run set to two skeletons. Validate feet on stairs, ragdoll recovery, facial playback, event timing and packaged performance.

### 0.19 · Open worlds and landscapes

- [ ] **0.19-1** Implement world partition cells, sublevels, layers, streaming volumes, async load and unload, persistence, map editor and regional budgets.
- [ ] **0.19-2** *In progress* - Add large coordinates and origin shifting. Keep physics, audio hooks, navigation, saves and editor selection aligned across cell transitions. [Evidence](src/lib.rs)
  - [x] Test large-coordinate tile crossings and regeneration of streamed buildings.
  - [x] Test metre-scale travel through both poles and camera-relative offsets from 2 m to 36,000 km. [Evidence](src/globe.rs)
  - [ ] Stream georeferenced terrain, with seam tests and a measured cache budget. [Plan](PLANET.md)
  - [ ] Verify origin shifts across persistent entities, audio, navigation, physics and saved scenes.
- [ ] **0.19-3** Build terrain creation, heightmap import, sculpt, raise, lower, smooth, flatten, erosion, texture paint, LOD, procedural mountains, valleys, caves and biomes.
- [ ] **0.19-4** Add foliage painting, procedural forests, grass, wind, road and river splines, lakes, ocean, water reflections, procedural buildings, cities and seeded generation graphs.

- [ ] **0.19-G** Release review. Drive a 10 km route twice, teleport and return. Verify no lost edits or visible seams, bounded resident memory and persistent state after unloading and restarting.

### 0.20 · Playable game and editor testing

- [ ] **0.20-1** *In progress* - Extend Play with selected viewport, separate window, standalone, simulate, possess and eject. Preserve Play Here, pause, restart and step. [Evidence](src/main.rs)
  - [x] Run Play Here, pause, single step, restart, stop and editor restoration. Launch a packaged player.
  - [ ] Add selectable viewports, separate preview windows, simulation-only mode and possession controls.
- [ ] **0.20-2** Add live inspection, simulation speed, controlled application of selected changes with undo, recording, replay and gameplay overlays.
- [ ] **0.20-3** Implement save migrations, inventory, quests, interactions and dialogue. Build gameplay templates using Rust and visual scripts.
- [ ] **0.20-4** Create the in-game UI designer and controller workflow described below. Add resolution previews and gamepad tests.
- [ ] **0.20-X4 · In-game UI** Implement drag-and-drop widgets, text fields, buttons, images, progress bars, sliders, scroll views, menus, HUDs, anchors, margins, responsive layout, animation, data binding and world-space UI. Add controller focus, localization and accessibility options. **Verify** Finish a mission with controller only. Test large text, remapping, long translations and three aspect ratios.

- [ ] **0.20-G** Release review. Complete a small driving and on-foot mission, save halfway, reload and finish in editor and standalone. Stop restores the original scene unless a reviewed change was applied.

### 0.21 · Scalable rendering, atmosphere and VFX

- [ ] **0.21-1** Implement instancing, frustum and occlusion culling, hierarchical depth, indirect GPU-driven draws, mesh clusters, automatic LOD, HLOD and virtualized geometry.
- [ ] **0.21-2** Add texture streaming, virtual textures, VRAM budgets, frame pacing, VSync and adaptive resolution. Validate shader and upload stalls.
- [ ] **0.21-3** Deliver advanced lighting, post-processing, atmosphere and effects work packages below. Add cloth, soft bodies, fracture and destruction budgets.
- [ ] **0.21-4** Build quality presets with feature detection and fallbacks. Compare dense city, forest and storm scenes at 1080p, 1440p and 4K.
- [ ] **0.21-X5 · Lighting and atmosphere** *In progress* - Add baked lighting, dynamic global illumination, screen-space reflections and optional ray tracing. Build physical sky, atmospheric scattering, day and night, volumetric clouds and fog, rain, snow, wind, wet surfaces and lightning. **Verify** Compare noon, sunset, rainy night and indoor transitions with ray tracing on and off.
  - [x] Run a bounded CPU bake, background live updates, gallery save and reload and deterministic path trace tests. [Evidence](src/baseline.rs)
  - [ ] Validate leaks and moving occluders, implement reflection and weather paths, and compare scenes across both platforms.
- [ ] **0.21-X6 · Post-processing** Implement bloom, motion blur, depth of field, color grading, LUTs, lens flare, grain, vignette and automatic exposure. Compare FXAA, TAA and MSAA on compatible paths. Evaluate FSR and DLSS with license, device and Rust integration checks. **Verify** Capture temporal ghosting, static detail, GPU time and input latency. Keep native resolution available.
- [ ] **0.21-X7 · Effects** Build CPU and GPU emitters, a VFX node editor, particle collision, vector fields, trails, volumetric effects, particle LOD and profiler. Ship fire, smoke, spark, rain, snow, dust, splash and lightning examples. **Verify** Stress overlapping emitters and enforce budgets. Verify effect cleanup after a world cell unload.

- [ ] **0.21-G** Release review. Publish GPU captures, peak VRAM and quality comparisons for each tier. No missing geometry during rapid motion, no forced hardware-only effects on unsupported devices.

### 0.22 · Spatial audio

- [ ] **0.22-1** Evaluate Kira and CPAL. Implement sources, listeners, spatial positioning, distance, Doppler, streaming, mixing, volume buses and effects.
- [ ] **0.22-2** Build reverb zones, physics occlusion, environmental loops and adaptive music. Handle device changes and focus loss.
- [ ] **0.22-3** Create an audio graph editor and voice budget profiler. Prepare microphone permission, mute and routing interfaces for multiplayer voice.
- [ ] **0.22-4** Author engine sounds, passing traffic, indoor ambience and mission music. Stream audio as cells load and unload.

- [ ] **0.22-G** Release review. Drive through a tunnel, switch output devices, pause and resume. Verify positional transitions, memory release and no buffer underruns in the test run.

### 0.23 · Navigation and AI

- [ ] **0.23-1** Build tiled navmesh baking, A* routing, runtime obstacles, avoidance and path debugging.
- [ ] **0.23-2** Add behavior trees, blackboards, state machines, hearing, sight, schedules and inspector traces.
- [ ] **0.23-3** Implement pedestrians, crowds, traffic, vehicle routes and distance-based simulation with update budgets.
- [ ] **0.23-4** Add a reproducible rush-hour route through streamed city cells. Record stuck agents, route failures and CPU cost.

- [ ] **0.23-G** Release review. Block a road, unload a cell and reload it. Agents reroute or wait safely. Report simulation cost at 10, 100 and 1,000 agents.

### 0.24 · Multiplayer

- [ ] **0.24-1** Evaluate Quinn or Renet. Build headless dedicated servers, listen servers, client sessions, lobbies, matchmaking adapters and optional Steam integration.
- [ ] **0.24-2** Implement server authority, validated RPCs, entity and property replication, relevancy, interest management and bandwidth limits.
- [ ] **0.24-3** Add prediction, reconciliation, interpolation, lag compensation, disconnect recovery, voice chat and a network profiler.
- [ ] **0.24-4** Build multiple local clients, multiplayer preview and a sandbox template. Script latency, loss and join-in-progress tests.

- [ ] **0.24-G** Release review. Two clients complete a shared pickup race at 100 ms round trip and 2% packet loss. Verify one award per pickup, convergence, reconnect and server logs.

### 0.25 · Cinematics and export

- [ ] **0.25-1** Reuse the timeline for camera, cut, rail, animation, lighting, event and audio tracks. Add keyframe interpolation and sequence nesting checks.
- [ ] **0.25-2** Build cinematic cameras, shake, focus, depth of field, playback and cutscene controls.
- [ ] **0.25-3** Implement fixed-time offline rendering, high-resolution screenshots, image sequences and video export with an approved encoder.
- [ ] **0.25-4** Produce a 30-second City Run trailer and replay it in the packaged game.

- [ ] **0.25-G** Release review. Export exactly 720 frames at 24 FPS. Verify cut positions, audio sync within one frame, cancellation and reproducible resumption.

### 0.26 · Distribution and collaboration

- [ ] **0.26-1** Build launcher, recent projects, project browser, creation wizard, engine version selection, migration dry runs and automatic backup recovery.
- [ ] **0.26-2** Complete Git and Perforce integration, asset locking, conflict reports and team workflows. Test two users editing shared content.
- [ ] **0.26-3** *In progress* - Implement dependency-based cooking, compression, incremental builds, packages, patches, installers and logs for debug, development, shipping and headless profiles. [Evidence](src/package.rs)
  - [x] Export referenced assets into a standalone player. Reject stale dependencies.
  - [ ] Implement cooking, compression, build profiles, incremental packages, installers and patches.
- [ ] **0.26-4** Complete the template suite below. Automate clean Windows and Linux builds, install, update and rollback with CI.
- [ ] **0.26-X8 · Templates** Build Empty 3D, first-person controller, third-person adventure, racing, open-world exploration, survival, platformer, RPG, multiplayer sandbox, city builder, physics playground, architectural visualization and cinematic projects incrementally as their dependencies land. **Verify** Create each from the wizard, run its defining interaction, package it and open the result on a clean machine.

- [ ] **0.26-G** Release review. On fresh machines without the editor or Rust toolchain, install a game, apply a patch, load an older save, roll back and launch again.

### 0.27 · Performance and reliability

- [ ] **0.27-1** Complete thread timelines, draw and triangle counts, CPU and GPU utilization where exposed, RAM, VRAM, asset IO, shader compile monitoring and frame captures.
- [ ] **0.27-2** *In progress* - Report frame times, p50, p95, p99, 1% and 0.1% lows, bottlenecks and regressions. Integrate tracing, Tracy or Puffin and Criterion as justified by measurements. [Evidence](src/performance.rs)
  - [x] Record median and p95 render times and adaptive-scale hysteresis.
  - [ ] Add low-percentile FPS, p99, bottleneck attribution and automated regression comparison.
- [ ] **0.27-3** *In progress* - Run automated soak, crash recovery, out-of-memory, corrupted asset, interrupted save and migration tests. Fix blockers and rerun the full platform matrix. [Evidence](src/soak.rs)
  - [x] Run the short soak and malformed asset tests.
  - [ ] Exercise eight-hour sessions, interrupted saves, memory pressure, recovery and migration failures on both platforms.
- [ ] **0.27-4** Have a second developer build a game from documentation alone. Track every manual workaround and close documentation gaps.

- [ ] **0.27-G** Release review. Pass an eight-hour editor and player soak on each target platform, 100 play-stop cycles and the agreed performance and memory budgets. Archive evidence and all residual risks.

### 1.0 · Production qualification

- [ ] **1.0-1** Freeze the supported API, project schema, hardware tiers, plugin compatibility rules and maintenance policy. Publish a support matrix and migration guide.
- [ ] **1.0-2** Complete API reference, examples, tutorials, troubleshooting, license review, dependency inventory and release notes.
- [ ] **1.0-3** Build release candidates from a clean checkout. Validate the reference game and an independently authored second project on both operating systems.
- [ ] **1.0-4** Review outstanding bugs, profiling reports, recovery evidence, accessibility and platform coverage. Assign owners and dates to accepted minor issues.

- [ ] **1.0-G** Release review. Release only after every required work package is accepted, with zero open data-loss or release-blocking defects. Describe the workloads actually qualified and avoid a universal AAA claim.

## Engineering decisions and risk controls

- Keep runtime, editor and gameplay code in Rust. Evaluate wgpu, WGSL, winit, egui, egui_dock, glam, bevy_ecs, Rayon, Rapier, Kira or CPAL, Quinn or Renet, Serde, uuid, notify, image, glTF and Zstandard through small prototypes. Record supported platforms, build cost, licensing, runtime cost and fallback before adopting a dependency.
- Keep the existing file format readable. Migrate copies, never the only source. Every migration needs fixtures, a backup and a recovery path. Keep independent Git history and user asset backups.
- Advanced interchange, vendor upscaling, video codecs and third-party services depend on licenses and platform access. Treat unsupported integrations as open decisions. A mock or missing dependency cannot count as completed integration.
- Track cross-version dependencies explicitly. At 0.14 prove physics foundations, then finish ragdolls at 0.18 and deformation at 0.21. At 0.15 accept static data and media metadata, then verify animation at 0.18, font rendering at 0.20, audio at 0.22 and video at 0.25. Verify audio streaming across world cells at 0.22 and network voice at 0.24.
- Share graph infrastructure across materials, gameplay, procedural worlds, VFX and audio. Keep separate type systems, validators and execution backends. Introduce the timeline in animation before adding cinematics.
- Build templates alongside each subsystem. Keep Windows and Linux packaging green from the start. Release engineering in 0.26 completes distribution workflows.

## Performance agreement

Proposed starting targets require named reference hardware before becoming release requirements. Measure 1080p at native scale and uncapped presentation first. Report display pacing separately from offscreen throughput. Compare CPU and GPU timelines without adding overlapping work. Record frame time distributions, memory peaks, render scale, visible objects and draw calls. Run three 60-second captures after warmup and a separate cold-start test.

| Workload | Proposed gate |
|---|---|
| City Run, 1080p, standard quality | 95th percentile frame time at or below 16.67 ms on the agreed baseline PC |
| Demo, 1080p, performance preset | 8.33 ms target on a designated high-refresh PC |
| 1440p and 4K | Establish native and upscaled budgets separately by hardware tier |
| Regression check | Investigate a repeatable increase above 10% in frame time or peak memory before merging |
| Stability | No unbounded growth across repeated routes, play sessions or asset reloads |

Frame budgets in milliseconds are 33.33 at 30 FPS, 16.67 at 60, 8.33 at 120, 6.94 at 144, 4.17 at 240, 2 at 500 and 1 at 1,000. Use the last two for small diagnostic workloads only. Record the actual target scene with every number.

## Definition of done

Every completed task needs a runnable example or reproducible test, updated documentation, error handling, a performance check where relevant and an evidence link in the backlog. Run native Windows and Linux checks on release candidates. Each review records pass, blocked or explicitly deferred with reason and owner. Deferred scope remains open. Production readiness applies only to the project types, hardware and workloads actually tested.

