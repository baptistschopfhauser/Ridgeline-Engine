# Ridgeline Engine 0.16.0 | Windows follow-up

[Editor tools and controls](TOOLS.md) covers camera paths, remapping, the second viewport, material effects and source recovery.

**[Renderer update](RENDERER.md)** | Ctrl+P > Sun shadows to toggle directional shadows.

**[Follow-up controls, tests and compatibility](FOLLOWUP.md)**

12 December 2026

This release covers the native Windows x64 CPU editor and standalone player. Direct3D 11 is experimental. Linux, direct GPU presentation, DX12 and Vulkan are outside this Windows qualification. The cross-platform roadmap remains open.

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

## Start

Extract the complete editor ZIP into a new writable directory. Run Ridgeline-0.16.0.exe. Open Levels and choose Meridian Bay. Press F5 to play and Esc to return. Use Ctrl+S to save the scene. Build exports a standalone folder under Builds. Keep Player.exe, player.mode and project-data together.

To open an existing project, first make a copy. Point the editor at the folder containing project-data. Use a PowerShell command like this one.

```powershell
.\Ridgeline-0.16.0.exe --project "D:\Games\MyProject" --cpu
```

F8 toggles the experimental Windows GPU path. Projects remember their renderer. The --cpu flag overrides it for one launch.

## 0.12 materials and lights

Save before loading Levels > Material Lab or using Ctrl+P > Material Lab. Switch to B first to leave A untouched. Build exports the active scene. The standalone Material Lab ZIP starts directly in Play. Its camera uses WASD and Q/E. To inspect the sample in the editor, open it from Levels.

Use Material > PBR / Lighting to enable GGX shading on an existing object. Roughness takes 0.04 to 1, metallic and ambient occlusion 0 to 1, emission 0 to 64 and scene exposure -8 to +8 EV. Base color controls the tint of a light as well as the object. Cycle the Light button between Off, Point, Spot, Area and Sun. Power is 0 to 10000. Use pitch and yaw to steer spot and sun lights. At most 16 explicit lights are allowed. Area lights use four samples. The built-in key light and analytic sky remain enabled.

The renderer uses metre units, sRGB inputs, linear floating-point lighting and Reinhard tone mapping into an 8-bit viewport. Lighting terms are computed per triangle. PBR objects support texture repeat or clamp, mask or opaque alpha, emission, analytic sphere normals and approximate ground contact shadows. Unmodified legacy materials keep the old shading path. PBR applies to the selected objects, not the editor grid.

The Windows CPU scope excludes tangent-space normal maps, true HDR display output, environment maps and probes, cascaded shadows, screen-space AO, Forward+ and deferred rendering. The profiler measures GPU Dispatch separately from end-to-end rendering and displays no GPU time if timestamps are unavailable. See benchmarks/windows-012.txt for local measurements. They exclude window presentation.

## 0.11 runtime and compatibility

Game > Parent accepts another object's numeric ID or 0 to detach. In Play a child follows parent translation and yaw relative to the authored world poses. Editing keeps world coordinates. Parent scale and pitch are not inherited. Cycles, missing parents and pickup parents are rejected. The static Rust kernel checks plugin versions and dependencies before calling systems. A full ECS, external reloadable plugins and a player-only binary are still planned.

Existing schema 1 files remain readable. Parenting or enabling new lighting writes schema 2. Keep a project copy for use with older editors. The Rust migration API refuses a downgrade that would lose features. The command --simulate validates the main scene and steps the runtime 600 times without creating a window. Ctrl+P > Cancel asset refresh discards a pending scan between files.

## Workspace

Scene A uses project-data/scene.json. Scene B uses project-data/scene-b.json. Existing 0.9 projects open as A. Save each changed tab before exiting. New sessions start on A. The tabs share assets, one viewport and project settings. Camera bookmarks, selections and edit histories are independent in memory. Ctrl+S saves the active scene, not its session history. The Timeline controls undo and redo, not animation playback.

Drag the dividers to resize the Outliner, Inspector and bottom tray. Ctrl+P opens the command palette. Search for Scene B, Console, Timeline or Reset panel sizes. Use Up, Down and Enter to choose. The console records the last 128 status changes. On Windows choose Float to move the tools to a separate window. Closing that window docks it. Its position and dimensions are stored in project-data/.studio/layout.json and constrained to the nearest work area on startup.

With the editor closed, use --validate-b, --recover-b or --build-b for the alternate scene. The corresponding commands without -b operate on A. In the editor, Build exports the active tab.

## Scene recovery

After the first save, each changed manual save backs up the previous valid scene to project-data/scene.json.bak. An unchanged save retains that backup. The editor flushes temporary files before renaming them. If backup creation fails, the current scene stays in place. Assets require separate backups.

Scene B uses scene-b.json.bak and requires --recover-b for restoration. If scene.json is missing or unreadable and the backup validates, the Windows editor offers restoration. A damaged file is preserved as scene.json.<timestamp>.damaged. For command-line recovery with the editor closed, use --project followed by the project directory and --recover. This refuses to replace a valid scene. Use --validate afterwards to check asset dependencies.

## Checks and boundaries

Windows release tests include scene round trips, backup failures, corrupt input, undo, Play state, CPU/GPU comparisons and export. A copied 0.8 project passed validation, CPU and GPU window checks and player startup. Source hashes were unchanged. RIDGELINE_WINDOW_CHECK=1 with --smoke exercises resize, minimize and restore using native windows and synthetic key messages. Manual keyboard testing, real device removal and native Linux validation remain outstanding.

The Windows workspace check edited and saved two scenes, reopened the editor, checked the restored tool window and edited B again. A simulated disconnected monitor test checks placement. Physical multi-monitor transitions and 125-200% scaling are unverified. Only Console and Timeline float. The full cross-platform 0.9 and 0.10 acceptance reviews remain open.

For an offline source ZIP, run cargo build --release --frozen from the extracted directory with Rust and the Windows MSVC build tools installed.
