# Ridgeline 0.16 follow-up

**[Renderer update](RENDERER.md)** | Ctrl+P > Sun shadows to toggle directional shadows.

This build keeps the 0.16 version and the original release tag intact. Use a copy of your project. Older builds cannot read the new variable-length graphs and may discard new editor flags when saving.

## Try the changes

Use Ctrl+P and type the command name. Commands act on the active scene. Save before switching templates.

| Command | Result |
| --- | --- |
| Second viewport | A live top view follows the main target. Click an object in the inset to select it. Click its title to close. Requires at least 420 by 250 viewport pixels. |
| Mark object | Toggle membership in the keyboard edit group. Arrow edits apply to marked objects plus the current selection. Clear marked objects ends the group. Gizmo drags affect the active selection only. |
| Align marked | Match X, Y or Z to the active selection. |
| Lock or unlock / Hide or reveal | Protect an object from edits. L and H indicate the state in the Outliner. Hidden objects still appear in Play. |
| Isolate selected / Show all | Hide the other objects or reveal all. Undo restores the previous visibility set. |
| Camera cinematic / Camera collision | Toggle acceleration and coasting or padded box sweeps for right-button flight. The camera can escape an overlapping box. Generated streets and orbit are outside the sweep. |
| Snap to surface below | Cast down from the selected box base to a collision box or ground. |
| Collision debug | Green boxes show solid scene objects. Orange boxes indicate pass-through objects. |
| Material clear coat / Material anisotropy | Toggle a second highlight or a directional specular lobe. These approximations run per triangle. |

In an image preview, choose **Apply as normal map**. Tangents come from triangle positions and UVs. Shading samples the map at each triangle center, so use a sufficiently tessellated mesh. **Clear normal map** removes the reference. Export includes referenced maps.

## Layered material example

Select a sphere in Material Lab. Open Material graph and click Wiring. Backspace over existing text, enter this line and press Enter. Esc cancels.

```text
u4 c0 #ff0000 #00ff00 m2,3,1 b0 #0000ff m4,6,5 o7
```

Number tokens from zero. The first two generate UVs and a checker mask. Nodes 2 and 3 supply red and green. Node 4 mixes them with mask 1. Node 5 makes bands from the same UVs. Node 7 mixes the checker result with blue. Node 8 outputs node 7. Use n0 instead of b0 for noise.

Custom wiring accepts 2 to 32 nodes. Inputs must refer to compatible earlier nodes. Invalid connections leave the saved graph and baked preview unchanged. Choosing a preset replaces custom wiring. Undo restores it. WGSL export generates source only.

## Verification and limits

The latest Windows run passed 96 tests across the library, editor, kernel and documentation. Clippy passed with warnings denied.

Run `python ci/native.py` from the repository with frozen Rust dependencies. Set RIDGELINE_REQUIRE_GPU=1 for hardware checks and RIDGELINE_TEST_COPY to a private fixture root for the legacy project test. The script now builds the executable before launching it. Run `cargo test --release --frozen --bin openworld-engine scene_handles -- --ignored --nocapture` separately to measure process handles. An isolated Windows run recorded 127 handles before and after 1,000 cycles. This checks process handles only.

The asset watcher rescans metadata and hashes files. Unchanged bytes and format reuse decoded data and previews in memory. A failed refresh retains the prior library. Changed hashes still require explicit relinking. The 1,000-file check compares an incremental refresh with an empty-cache rebuild. A separate scene test covers shared color and normal references.

The Windows CPU editor remains the primary target. D3D11 is experimental. Native Linux, hosted CI, real device loss, physical monitor transitions and manual DPI testing remain unverified. wgpu, DX12, Vulkan, Rapier, full docking, ECS migration, per-pixel shadowing, advanced asset formats and a visual node canvas remain open. See DEVELOPMENT_BACKLOG.csv for the individual acceptance conditions.
