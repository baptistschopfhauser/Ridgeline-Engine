# Ridgeline Engine 0.8.1 RC1

The native Rust editor still uses the CPU. Executable identifiers remain compatible with OpenWorld 0.8. Run the new EXE next to project-data or use --project with a copy. Do not overwrite your original scene while testing.

## Editor controls

- Ctrl+P opens action and scene object search. Enter chooses the first result. Esc cancels.
- F11 hides the panels inside the editor window. F11 restores them.
- Drag the Outliner right edge or the top of the Content Browser. Sizes persist in project-data/.studio/layout.json. Search for Reset panel sizes to restore defaults.
- Stats → Profiler displays render timing and allocated frame buffers. These are CPU measurements. Rust panic reports are written under the system temporary directory in Ridgeline-crashes. They may contain local paths and are never uploaded automatically.

## Windows evidence

49 checks passed in release mode including opt-in tests and a copied private 0.8 project. The editor and exported player passed startup checks. The fixed camera yaw sequence, scene counts and memory samples are in benchmarks/windows-rc1.txt. Treat the results as local measurements only. No user scene data belongs in CI artifacts.

## Repeat the checks

Use Rust stable, Python 3 and the platform build tools from BASELINE.md. Run from the checkout root.

    cargo fmt --all -- --check
    cargo clippy --all-targets --frozen -- -D warnings
    cargo build --release --frozen
    python ci/native.py

On Linux install X11 headers, xvfb and xauth. Run the last command as xvfb-run -a python3 ci/native.py. For an optional private test, set RIDGELINE_TEST_COPY to a local copy containing project-data before running. Never set it on public CI. The optional test returns immediately without a copy. Private round trips stay in target/private-check.

The workflow runs on push, pull requests, manual dispatch and Mondays. Keep RIDGELINE_GPU_RUNNERS unset until trusted dedicated Windows and Linux runners with the ridgeline-gpu label, Python, Cargo and interactive displays are available. Setting it to enabled schedules the same CPU baseline on these machines. GPU-specific validation is still required when the backend lands.

## Outstanding acceptance work

Run hosted CI and native Linux checks. Exercise F5, Esc and exported games on both systems. Compare captures against the 0.8 references. Check the planned GPU libraries once registry access is available. The renderer interface currently accepts immutable inputs, target dimensions, picking and timing. UI presentation still consumes CPU pixels. DX12, Vulkan, GPU fallback, docked or floating windows, multiple scenes and viewports, and full theme and DPI work remain open. No GPU or workspace release has been tagged.
