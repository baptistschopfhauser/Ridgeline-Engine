# Ridgeline Engine

Ridgeline is a native Rust 3D editor and game engine. Build a scene, fly through it and press **F5** to play. The Windows build uses a CPU renderer with an experimental D3D11 path. Native Linux validation remains open.

## Lighting update | Ridgeline 0.16

![Realtime gallery with reflected walls and filtered shadows](docs/gallery-realtime.png)

The **Lighting** build includes filtered lightmaps, contact shading and local reflections on glossy spheres. The [gallery comparison](LIGHTING.md) shows matching cameras and CPU timings. Choose **Live** or **Bake** to refresh an older lighting solution. Use **Edge AA** to compare silhouettes.

## Editor and planet flight

![Ridgeline editor with object search and transform tools](docs/editor.png)

Extract **Ridgeline-Editor-0.16-Lighting.zip** into a writable folder and run **Ridgeline.exe**. This package opens the baked gallery in its own project. Use **Ctrl+P** to search commands or click the globe on the toolbar.

To update an existing Windows workspace from this source checkout, close the editor and run `.\ci\Install-Editor.ps1 -Workspace ..` from the repository if the parent folder holds your project. The script builds offline, archives the previous executable when needed and installs **Ridgeline.exe** beside **project-data**. [German instructions](docs/guide-de.md)

- [Planet flight](PLANET.md) explores an Earth-sized procedural sphere from two metres above the ocean to orbit. Press **1** through **4** to switch altitude, **Esc** to return.
- [Light gallery](LIGHTING.md) covers live diffuse probes, baked lighting, time of day and CPU path-traced stills.
- [Development plan](DEVELOPMENT_PLAN.md) and [feature roadmap](FEATURE_ROADMAP.md) track verified work and open milestones.

![Planet flight](docs/planet.png)

[Editor tools and controls](TOOLS.md) covers transform hierarchies, material cache profiling, camera paths, remapping, the second viewport, material effects and source recovery.

## Neon Courier | Third-person showcase

![Neon Courier in Meridian Bay](docs/courier.png)

Save the current scene, open Ctrl+P, choose **Neon Courier** and press F5. Walk to the mint beacon and press F beside the coupe. [Game controls and export](NEON_COURIER.md)

**[Renderer update](RENDERER.md)** | Ctrl+P > Sun shadows to toggle directional shadows.

**[Follow-up controls, tests and compatibility](FOLLOWUP.md)**

**[0.16.0 Windows follow-up](RELEASE.md)** | Windows CPU and experimental Direct3D 11 | Linux CPU validation pending

## Meridian Bay

![Meridian Bay at sunset with the next gate and street map](docs/bay.png)

Extract **Ridgeline-Meridian-Bay-0.16.0.zip** and start **Player.exe**. In the editor, save your work first, press **Ctrl+P**, search for **Meridian Bay**, then press **Enter** and **F5**. The template replaces the active scene. Stop Play and use Undo to return. The command-line option `--build-bay` exports a fresh copy.

Explore the street grid or chase the highlighted gate. Take the first right after the second gate. Pass all 12 gates in order to record a lap. The best time lasts until you restart. Buildings stream around the car on a repeating grid. This is a solo time trial with no AI traffic.

| Keys | Driving |
| --- | --- |
| W / S | Accelerate / brake and reverse |
| A / D | Steer |
| Shift / E | Boost / handbrake |
| C | Recover with a three-second penalty |
| Space / R | Pause / restart |
| Esc | Leave Play |

## Editor additions

- Search **Ctrl+P** for aligned views, camera sensitivity, orbit or Move hierarchy. The hierarchy commands move a branch along X in one undo step.
- Try **Physics playground** and press F5. In Game, **Drop** applies vertical gravity to root boxes. Use unrotated boxes with clear space above a support. This solver handles vertical contact with the ground, static boxes and other dropping boxes. Slopes, joint constraints and general rigid-body dynamics remain open.
- Use Favorite in the asset preview. Search for **Show favorite assets**. Favorites follow content hashes. A failed refresh retains the last valid library in memory.
- Open Material Lab, select a sphere and search for **Material graph**. Try a preset, change the UV scale or pattern and swap the colors. The graph bakes a texture for preview and playback. WGSL exports source only. Glass and foliage are surface presets without refraction or subsurface scattering.

![Material graph on a selected Material Lab sphere](docs/graph.png)

[Quick start](#quick-start) · [Editor controls](#editor-controls) · [German guide](docs/guide-de.md) · [Roadmap](DEVELOPMENT_PLAN.md) · [Backlog](DEVELOPMENT_BACKLOG.csv)

## Quick start

For the Lighting Windows package, extract the ZIP to a writable folder and launch `Ridgeline.exe`. New projects start on CPU. Existing projects keep their renderer preference. Use `--cpu` to override it. See [save recovery and release scope](RELEASE.md).

### Try Material Lab

Save your work. Switch to Scene B, press **Ctrl+P**, enter **Material Lab** and press Enter. The sample replaces the current scene and supports Undo. The seven columns increase roughness, the four rows increase metallic. Select a sphere and open **Material → PBR / Lighting**. Click a value, type a number and press Enter. Select Warm key or Cool rim and move it with Q. F5 runs the scene.

[Indoor render](docs/indoor.png) · [Outdoor render](docs/outdoor.png) · [GPU timestamps](benchmarks/windows-012.txt)

### Two scenes in one project

Switch between **Scene A** and **Scene B** in the toolbar. Ctrl+S saves only the current tab. An asterisk marks unsaved edits. Each scene keeps its selection, camera, undo and redo stacks during the session. F5 runs the active scene. Build exports it.

Open **Console** or **Timeline** next to the content filters. **Float** opens the tools in their own Windows window. **Dock** brings them back. Use Ctrl+P to search for actions, objects and assets. Arrow keys move through the results and Enter selects one.

### Build from source

Install stable Rust with Cargo and a native linker. Windows builds use the MSVC C++ build tools and Windows SDK. On Debian or Ubuntu, install `build-essential` and `libx11-dev` and use an X11 or XWayland session.

Clone this repository in GitHub Desktop, then choose **Repository → Open in Terminal** and run

```sh
cargo run --release --locked
```

The first build downloads the locked dependencies. The executable retains the name `openworld-engine` for compatibility with OpenWorld Studio projects.

### Try City Run

1. Open **Levels → City Run** to load the 260-object sample. Save any existing work first.
2. Select a building in the Outliner and press **F** to frame it. Drag the colored handles to edit it.
3. Press **F5** to drive. Use **WASD** and collect the 40 gold cubes.
4. Press **Esc** to return to the scene. The simulation runs on a copy.

## Editor controls

| Input | Action |
| --- | --- |
| Hold right mouse + move mouse | Look around |
| Hold right mouse + WASD | Fly through the scene |
| Q / E during flight | Descend / ascend |
| Shift / wheel during flight | Boost / adjust speed |
| Q / W / E outside flight | Move / scale / rotate |
| Ctrl + P | Search commands and scene objects |
| F11 | Expand the viewport or restore the panels |
| Ctrl + 1–3 / 1–3 | Save / recall a camera position for this session |
| F5 / Shift + F5 | Play from spawn / play from the camera position |
| Space / R / Esc during play | Pause / restart / stop |
| Ctrl + S / Ctrl + Z / Ctrl + Y | Save / undo / redo |

Drag the Outliner or Content Browser divider to resize it. Search for **Reset panel sizes** in the command palette to restore the defaults.

## Projects and builds

Keep each game in its own directory. To open a separate project, validate its saved scene, or package a standalone player, run the corresponding command from the repository root.

```sh
cargo run --release --locked -- --project ../MyGame
cargo run --release --locked -- --project ../MyGame --validate
cargo run --release --locked -- --project ../MyGame --build
```

Save the scene before validating or building. The player and its referenced assets go under `MyGame/Builds/`. Keep the whole player folder together. Use `--build-demo` instead of `--build` to package the starter scene.

**Back up your game separately.** Git excludes local project data, generated builds, and recovery archives. The repository contains engine source, tests, and starter asset generators.

## Development

```sh
cargo fetch --locked
cargo fmt --all -- --check
cargo clippy --all-targets --frozen -- -D warnings
cargo test --release --frozen
cargo build --release --frozen
```

The [native checks](.github/workflows/native.yml) also exercise editor startup, scene validation, benchmarks, and the exported player. See [the checkpoint report](CHECKPOINT.md) for the Python test driver and [baseline recovery](BASELINE.md) for offline builds.

## License

Ridgeline Engine is licensed under the [MIT License](LICENSE).

## Roadmap

| Milestone | Scope | Status |
| --- | --- | --- |
| 0.8.1 | Native checks, regression fixtures, profiling | Release candidate |
| 0.9 | GPU viewport and player using wgpu, DX12 and Vulkan | CPU stable on Windows, D3D11 experimental |
| 0.10 | Dockable workspace, multiple scenes and viewports | Two scenes, independent cameras, floating Windows session tools |
| 0.11 | Runtime kernel | Stable IDs, hierarchy, static systems, headless simulation |
| 0.12 | Material Lab | Windows CPU release with optional experimental D3D11 |
| 0.13–0.16 | Viewport, physics, assets and graph | Windows CPU subset and Meridian Bay |

Press **F8** on Windows to switch between CPU and GPU in the editor or player. The editor remembers your choice per project. Use **F5** to play and **Esc** to stop. See [preview measurements and limitations](PREVIEW.md).
