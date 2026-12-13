# Neon Courier | First playable

An original third-person delivery game in Meridian Bay, built with the native Rust Ridgeline engine.

## First run

Launch Neon-Courier.exe from the extracted game folder. Keep player.mode and project-data beside it. In the editor, save the current scene first. Press Ctrl+P, search for Neon Courier, press Enter, then F5. Stop with Esc. Undo returns to the previous scene. The command-line flag `--build-courier` exports a fresh standalone copy.

Walk forward into the mint ring to collect your first parcel. Approach the orange coupe and press F. Drive north along the starting road. Brake at the next major intersection. Press F once nearly stopped, then walk into the beacon on the east sidewalk. Each delivery earns $250. Continue around six stops or leave the route and explore.

## Controls

| Input | Action |
| --- | --- |
| WASD | Camera-relative walking or driving. S brakes before reversing |
| Right mouse drag | Orbit horizontally and vertically. The driving camera follows again after two seconds of movement |
| Mouse wheel | Change camera distance |
| Q / E and Up / Down | Orbit and tilt on foot |
| Shift | Sprint or boost on asphalt |
| J | Jump on foot |
| F | Enter within 3.6 m or exit below 2 m/s |
| E in car | Handbrake |
| C | Recenter camera |
| H | Hide or show the standalone HUD |
| Space / R | Pause or resume / restart from the beginning |
| Esc | Exit standalone or stop editor Play |

The north-up map shows the courier in white, the camera direction in gold, the coupe in orange and the next destination in mint.

## Scope

This build has one drivable coupe, an animated courier, ambient pedestrians and a repeating procedural city. Pedestrians, palms and street furniture are scenery. Walking collision uses building and vehicle boxes. Jumping is visual and does not clear obstacles. Camera collision can bring the view close to the character near walls. Delivery progress lasts for the current session. There is no traffic simulation, audio, multiplayer, indoor space or persistent progression.

The editor and standalone use the same fixed-step game code. The city, character and markers are generated at runtime. Their individual parts are not editable Outliner objects.
