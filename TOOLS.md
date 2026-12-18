# Ridgeline 0.16 editor tools

Back up existing projects before saving. Older builds may discard new scene fields. Use Ctrl+P to run the commands below.

## Horizon workspace

The top toolbar groups play, editing, scene tabs, planet flight and renderer controls. In smaller windows, use the globe and chart icons for Planet and Stats. **Ctrl+P** is available at all editor widths. See [planet controls](PLANET.md) and [lighting controls](LIGHTING.md).

Use **Filter objects** in the Outliner to search by name or enter an exact ID such as `#42`. The count shows visible matches. Press Enter to select the first result. Press Esc while editing or click the x button to clear the filter. The asset search in Content stays independent. Indented rows are children. Layer numbers appear for objects outside the default layer.

The viewport shows the current shortcut for each transform tool. The defaults are Q for Move, W for Scale, E for Rotate and R for Reset. The colored strip in the inspector marks the active group. The footer displays the latest status without covering the camera controls.

## Selection and placement

Ctrl+click toggles a visible, unlocked object. Ctrl+drag selects a rectangle and Ctrl+Shift+drag draws a lasso. Grab a selected object in Move to move the selection together. Alt+drag duplicates the active object in one undo step.

- Use `Save group 1` and `Recall group 1` with slots 1 through 8. Groups can overlap.
- Use `Assign layer 1`, `Toggle layer 1` and `Select layer 1` with layers 1 through 8. Objects start on layer 1.
- Run `collect Skyline` and press Enter. Search for Skyline to recall it. Each object belongs to one named collection. Use `Remove from collection` to clear it.
- Use `Local axes toggle` in Move and drag colored handles for planar movement.
- Run `pivot 0 -0.5 0` to anchor the bottom center during rotation and scale drags. Run `pivot` to reset.
- Try `Snap pivot to nearest vertex` for a visible target or `Snap to mesh below` for a vertical triangle cast from the base center.

## Materials

![Node canvas](docs/nodes.png)

Open `Material Lab`, select a sphere and choose a preset in `Material graph`. Open Canvas or run `Node canvas`. Drag cards to move them, drag the background to pan and scroll to zoom. Connect a mint output to a gold input on a later compatible node. Check the live preview and use Undo or Redo to compare edits. Back or Esc exits. Wiring persists with the scene. Card positions last for the session. Add nodes through Wiring. WGSL export produces source only.

## Diagnostics and physics

Use `View wireframe` (CPU), `View normals` (face normals), `View unlit` or `View shader cost estimate` (heuristic). Restore with `View lit`.

In `Physics playground`, try `Drop bounce high` (75%), soft (30%) or off. Use `Drop collision group 1` through 8 independently of editor layers. The solver sweeps falling boxes against oriented boxes using 15 separating axes. It handles vertical drops onto slopes. Sliding and horizontal rigid body motion remain open.

## Navigation and keys

- Save views with Ctrl+1, Ctrl+2 and Ctrl+3. Use at least two slots with matching projection. Run `Camera path` for a three-second transition between each pair. Esc stops playback. Paths interpolate manually placed views and can pass through geometry. Slots last for this session.
- Use `Camera collision toggle` for sphere sweeps against visible collision triangles during free flight and orbit. On contact the orbit center shifts to keep the eye outside the surface.
- Run `Second viewport`. Right-click a point to center the top view. Scroll over it to zoom around the pointer. Left-click to select. Close and reopen to match the main camera center.
- Right-click an Outliner row to focus, duplicate, lock, hide, isolate, show all, snap or mark. Hover the toolbar for hints. Recent status changes appear above the viewport footer.
- Run `Bind WREX` for W move, R scale, E rotate and X reset. `Bind QWER` restores the defaults. Supply four unique letters in that order. F, I, J, K, L, O and U are reserved. These bindings stay in the project layout and leave Play and free flight controls unchanged.

## Material examples

In Wiring, paste or type `u4 t0,30,-25,10 w1 #123854 #6bded3 m3,4,2 o5`. The transform takes a zero-based UV input, degrees and two signed offsets in hundredths of a tile. Rotation is around the UV origin. Waves provides a static mask. Both nodes support rewiring, texture baking and WGSL source export.

- `Material environment refraction toggle` samples the sky gradient using a fixed refractive index of 1.5. Objects behind the surface are not visible through it.
- `Material thin scattering toggle` adds approximate warm backlighting for thin materials.
- `Material area quality cycle` switches between 1, 4 and 16 area-light samples per material. The default is 4.
- `Material metrics` reports distinct scene graphs, resident baked textures and selected material settings. Counts refer to textures and graphs, not compiled shader permutations.

## Asset recovery

The editor keeps source copies in `project-data/.studio/derived-v1/sources` after successful imports, including files too large for the decoded cache. Run `Restore missing scene assets` to recreate referenced meshes, base textures and normal maps in the assets folder with content-based names. The editor verifies the hash and parses the backup before writing. It never replaces existing files. Move broken originals out of assets before refreshing. Backups cannot restore files lost before the first successful import. The 32 MiB source limit still applies.

Decoded entries use checksums and atomic replacement. The 16 MiB entry and 1.4 million pixel or scalar limits apply only to decoded entries. There is no automatic eviction. Source copies consume disk space even after deleting originals. Keep separate backups before clearing the cache.

## Transform hierarchies

1. Ctrl+click the children in the viewport. Click the intended parent in the Outliner.
2. Run `Parent marked objects to active` with Ctrl+P. The objects retain their current world poses. Linking clears the marks. A > prefix in the Outliner identifies a child.
3. Translate, scale or rotate the parent. A drag uses the initial scene for every pointer sample and forms one undo step. Protected descendants prevent a partial edit. Explicitly moved members of a multi-selection receive the edit once.
4. Use `Select parent in Outliner` to navigate up or `Detach active from parent` to preserve the current world pose without further inheritance.

Runtime systems can call `Runtime::set_pose` with an object ID, position, yaw, two tilt angles and scale before a fixed tick. Angles use degrees. The scene stores world poses. The engine applies parent changes relative to the pose at Play start. Scale ratios apply component by component. Rotated children under nonuniform scaling cannot represent shear.

## Material cache profiling

Open Performance stats and expand Profiler. Graphs counts resident baked textures in the main view. Bakes counts textures generated during its latest rendered frame. The MiB figure covers their pixel buffers and is included in Host buffers. Once the cache exceeds 128 entries, the renderer removes unused graphs while retaining active materials. The threshold is not a hard memory cap.
