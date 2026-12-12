# Ridgeline 0.9 Preview 3

Windows build 0.9.0-alpha.3, 12 December 2026. Extract the Windows archive into a new writable directory and run Ridgeline-0.9-preview3.exe. The archive opts into D3D11. New projects otherwise start on CPU. Use F8 to switch, F5 to play and Esc to return. To recover, run the executable with --cpu. For an existing project, use --project "path" before --gpu or --cpu.

## Compact GPU readback in Preview 3

Open Stats, then Profiler. GPU readback reports the output copied per frame, excluding uploads and presentation. Each submitted object gets a temporary slot. Up to 255 slots fit alongside RGB in a single 32-bit word. Slot zero preserves the background, including contact shadows. Full scene IDs are restored on the CPU. Frames with more slots use the original two-word layout.

At 1280 x 720 the compact layout transfers 3.52 MiB instead of 7.03 MiB. This halves output bytes, with no guarantee of a proportional frame time improvement. A Windows test switches between 255, 256, one and zero draws and checks black pixels, large IDs and the background.

## Recovery in Preview 2

If Direct3D reports a removed device, the engine redraws that frame on CPU, including selection IDs. It tries a fresh device once at the next nonempty frame. A second loss or a failed restart leaves CPU rendering active. Press F8 to try again. A missing adapter or excessive workload goes directly to CPU.

Tests inject startup failure and repeated removal using a Windows software D3D device (WARP). They compare CPU pixels and selection IDs, skip zero-sized frames and verify cancellation. Physical driver resets still need validation.

## Windows measurements from Preview 1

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
