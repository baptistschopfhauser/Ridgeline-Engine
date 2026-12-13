# Ridgeline 0.16 editor tools

Back up existing projects before saving. Older builds may discard new scene fields. Use Ctrl+P to run the commands below.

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

## Asset recovery

The editor stores checksummed entries in `project-data/.studio/derived-v1` using atomic replacement. A cached mesh can survive a malformed source edit across restarts. Keep originals for export and recovery of missing files. Entries above 16 MiB and assets above 1.4 million pixels or scalar values are skipped. There is no automatic eviction.
