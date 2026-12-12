# Ridgeline Engine 0.9.0 | Windows Stable

12 December 2026

This release covers the native Windows x64 CPU editor and standalone player. Direct3D 11 is experimental. Linux, direct GPU presentation, DX12 and Vulkan are outside this Windows qualification. The cross-platform roadmap remains open.

## Start

Extract the complete editor ZIP into a new writable directory. Run Ridgeline-0.9.0.exe. Open Levels and choose City Run. Press F5 to play and Esc to return. Use Ctrl+S to save the scene. Build exports a standalone folder under Builds. Keep Player.exe, player.mode and project-data together.

To open an existing project, first make a copy. Point the editor at the folder containing project-data. Use a PowerShell command like this one.

```powershell
.\Ridgeline-0.9.0.exe --project "D:\Games\MyProject" --cpu
```

F8 toggles the experimental Windows GPU path. Projects remember their renderer. The --cpu flag overrides it for one launch.

## Scene recovery

After the first save, each changed manual save backs up the previous valid scene to project-data/scene.json.bak. An unchanged save retains that backup. The editor flushes temporary files before renaming them. If backup creation fails, the current scene stays in place. Assets require separate backups.

If scene.json is missing or unreadable and the backup validates, the Windows editor offers restoration. A damaged file is preserved as scene.json.<timestamp>.damaged. For command-line recovery with the editor closed, use --project followed by the project directory and --recover. This refuses to replace a valid scene. Use --validate afterwards to check asset dependencies.

## Checks and boundaries

Windows release tests include scene round trips, backup failures, corrupt input, undo, Play state, CPU/GPU comparisons and export. A copied 0.8 project passed validation, CPU and GPU window checks and player startup. Source hashes were unchanged. RIDGELINE_WINDOW_CHECK=1 with --smoke exercises resize, minimize and restore using native windows and synthetic key messages. Manual keyboard testing, real device removal and native Linux validation remain outstanding.

For an offline source ZIP, run cargo build --release --frozen from the extracted directory with Rust and the Windows MSVC build tools installed.
