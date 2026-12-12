# Ridgeline 0.9 Preview 1

Windows build 0.9.0-alpha.1, 12 December 2026. Extract the Windows archive into a new writable directory and run Ridgeline-0.9-preview1.exe. The archive opts into D3D11. New projects otherwise start on CPU. Use F8 to switch, F5 to play and Esc to return. To recover, run the executable with --cpu. For an existing project, use --project "path" before --gpu or --cpu.

## Windows measurements

One local 1280 x 720 run, 18 timed frames per case. Times include readback and exclude window presentation. They cannot predict displayed FPS.

| Scene | Mode | CPU ms | D3D11 ms |
| --- | --- | ---: | ---: |
| Demo | Editor | 7.30 | 3.42 |
| Demo | Play | 6.99 | 3.59 |
| City Run | Editor | 12.36 | 3.84 |
| City Run | Play | 5.37 | 3.31 |

Run cargo test --release --frozen gpu_demo_parity -- --nocapture on a Windows GPU host. The comparison allows fewer than 0.1% differing picking IDs and 1% differing color pixels. Both scenes passed in editor and Play. The overload test also verified CPU recovery. The copied 0.8 project passed validation, CPU and GPU startup, export and GPU player startup. Automated key messages exercise Play and Stop. Visible interactive checks remain open.

## Limits

The CPU still projects and bins triangles. A Direct3D 11 compute shader handles depth, texture sampling, color and picking in tiles. The editor reads results back for composition. Native GPU presentation, device-loss qualification, DX12 and Linux Vulkan remain open. Linux retains the CPU renderer and needs a native test run.
