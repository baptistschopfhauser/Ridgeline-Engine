# Ridgeline 0.16 renderer update

Open **Material Lab**. Press **Ctrl+P**, search for **Sun shadows** and press Enter. Toggle again or use Undo to return to contact shadows. Save the scene to keep the setting in Play and exported games. The feature starts off in existing scenes.

| Contact shadows | Directional shadows |
| --- | --- |
| ![Contact shadows](docs/sun-false.png) | ![Two cascades](docs/sun-true.png) |

Two 256 by 256 light-space depth maps cover 32 and 128 metres around the camera target. They blend at the edges. Ground pixels and PBR triangle centers receive the built-in sun shadow. Scene meshes cast opaque shadows. Local lights, generated city tiles, transparent cutouts and self-shadowing are outside this pass. The maps are computed on CPU for both backends. Beyond 250,000 caster triangles or eight million candidate samples the frame discards partial maps and uses contacts. This option can increase CPU time.

## Sphere lighting and visibility

The [gallery](LIGHTING.md) exercises the CPU and Direct3D 11 paths. Procedural spheres use 1,216 triangles, increasing to 4,992 near the camera within the triangle budget. The renderer evaluates linear lighting at shared vertices with inverse-transpose normals. It clips and interpolates the diffuse and specular terms with perspective correction. The existing face-based normal map path stays separate. This still approximates very sharp highlights.

Both paths filter lightmaps with fixed-point bilinear weights inside the selected chart. In ordinary scenes the procedural floor shadow pass can skip pixels covered by objects. Vehicles and city geometry use the original order because they share the background ID. A spatial luma-based edge pass is available in Lighting. It changes colour only and runs on the CPU after D3D11 readback.

## Renderer interface

Scaling, picking, overlay extraction and the main and inset presentations now go through Renderer. Windows D3D11 still reads back pixels for the native window. DX12 and Vulkan remain open.

Windows tests compare Demo and City Run across three scales with move, scale and rotate gizmos. The checked viewport interior allows less than 1% differing pixels and less than 0.5% differing sampled IDs. The shadow test checks scene serialization, Undo and CPU/D3D11 agreement. The Lighting follow-up passed 140 Windows tests, including smooth ellipsoid clipping, ID stability, cubemap validation and lightmap chart isolation.

## Windows shader development

Press F8 to enable D3D11. Ctrl+P > Reload D3D11 tile shader reloads the built-in compute shader. For development, set RIDGELINE_TILE_SHADER to the absolute path of a trusted copy of src/tiles.hlsl before launching. Edit that file and repeat the command. Keep resource bindings and thread group dimensions unchanged. This action is explicit and applies to the current device only. A compilation or shader creation error preserves the previous shader. Recreating the device restores the built-in shader.

The in-process cache holds up to eight HLSL bytecode entries and clears when a ninth source is compiled. This does not compile material WGSL.
