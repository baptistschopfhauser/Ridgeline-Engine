# Planet flight

![The procedural globe at 12,000 km](docs/planet.png)

Use **Planet** on the toolbar or **Ctrl+P** and search for **Planet**. The globe icon opens the same view in a narrow window. The flight is a separate editor mode. It leaves the scene document, selection, undo stack and viewport camera intact.

| Input | Result |
| --- | --- |
| WASD, Shift | Fly along the sphere, hold Shift for four times the speed |
| Right mouse drag or arrow keys | Turn and tilt |
| Q / E or mouse wheel | Descend or ascend with speed scaled to altitude |
| 1, 2, 3, 4 | Set height and pitch at the current location to 2 m, 10 km, 400 km or 12,000 km |
| R | Restore the starting position, heading and altitude |
| Esc | Return to the editor |

**Try a flight.** Start on the globe, move sideways with D and pick a coastline. Press 3 to inspect the horizon, then 2 to fly near the cloud layer. Press 1 to see the surface. The starting point is over water. Turn with the right mouse button, then climb with E. Click any altitude button to restore a useful viewing pitch.

![Two metres above the water](docs/ground.png)

## What is at real scale

The reference sphere has a radius of 6,371,000 metres. The public Rust module [globe](src/globe.rs) stores a double-precision camera frame and transports the heading along a great circle. The coordinates refer to the generated globe. Local offsets are computed before conversion to 32-bit floats. The altitude range is 2 m through 36,000 km. Horizon distance is the straight line to the tangent point.

Land, ice, water shading and cloud cover are procedural. The ocean uses static surface normals for small waves. Continents have no elevation geometry or local collisions. This build has no real map, city data, orbit simulation, solar system, or playable globe export. Its CPU renderer uses a lower resolution during motion and refines the still view on a worker. D3D11 switching in the main editor has no effect on the flight renderer.

![Orbit view at 400 km](docs/orbit.png)

## Next engineering steps

- [x] Validate metre-scale motion after a full trip over both poles, longitude wrapping and centimetre offsets at orbital distances.
- [x] Exercise camera controls, editor isolation, resize handling and rejection of outdated worker frames.
- [ ] Define a geodetic ellipsoid, elevation datum and reversible conversion between geographic, Earth-centred and local coordinates.
- [ ] Stream terrain patches with screen-space error, a bounded cache, seam tests and a local height source. Validate both the anti-meridian and polar caps.
- [ ] Import licensed elevation and imagery for one test region. Record source, resolution, attribution and missing data per tile.
- [ ] Link the local scene, physics, audio and navigation to a moving origin. Walk and drive a measured route, leave orbit and return to the same saved objects.
- [ ] Profile terrain on Windows and Linux before adding nested reference frames for moons, planets and larger distances.
