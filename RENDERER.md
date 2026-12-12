# Ridgeline 0.16 renderer update

Open **Material Lab**. Press **Ctrl+P**, search for **Sun shadows** and press Enter. Toggle again or use Undo to return to contact shadows. Save the scene to keep the setting in Play and exported games. The feature starts off in existing scenes.

| Contact shadows | Directional shadows |
| --- | --- |
| ![Contact shadows](docs/sun-false.png) | ![Two cascades](docs/sun-true.png) |

Two 256 by 256 light-space depth maps cover 32 and 128 metres around the camera target. They blend at the edges. Ground pixels and PBR triangle centers receive the built-in sun shadow. Scene meshes cast opaque shadows. Local lights, generated city tiles, transparent cutouts and self-shadowing are outside this pass. The maps are computed on CPU for both backends. Beyond 250,000 caster triangles or eight million candidate samples the frame discards partial maps and uses contacts. This option can increase CPU time.

## Renderer interface

Scaling, picking, overlay extraction and the main and inset presentations now go through Renderer. Windows D3D11 still reads back pixels for the native window. DX12 and Vulkan remain open.

Windows tests compare Demo and City Run across three scales with move, scale and rotate gizmos. The checked viewport interior allows less than 1% differing pixels and less than 0.5% differing sampled IDs. The shadow test checks scene serialization, Undo and CPU/D3D11 agreement. The full Windows run passed 96 tests.

## Windows shader development

Press F8 to enable D3D11. Ctrl+P > Reload D3D11 tile shader reloads the built-in compute shader. For development, set RIDGELINE_TILE_SHADER to the absolute path of a trusted copy of src/tiles.hlsl before launching. Edit that file and repeat the command. Keep resource bindings and thread group dimensions unchanged. This action is explicit and applies to the current device only. A compilation or shader creation error preserves the previous shader. Recreating the device restores the built-in shader.

The in-process cache holds up to eight HLSL bytecode entries and clears when a ninth source is compiled. This does not compile material WGSL.
