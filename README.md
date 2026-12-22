# EVE Screensaver

EVE Screensaver is a Windows screensaver written in Rust and Direct3D 11 that renders 54 EVE Online scenes directly from a local EVE Online installation. It parses CCP's `.black` Space Object Factory files, Granny2 `.gr2` meshes, `.dds` textures and cubemaps, and EVE's own compiled `.sm_hi` DirectX 11 PBR shaders at runtime.

No EVE Online files are stored in this repository or bundled in `EveScreensaver.scr`. Every ship, station, planet, nebula cubemap, and shader is read on demand from your EVE Online SharedCache directory.

![Jita IV-4 Caldari Navy Assembly Plant undock with ship traffic and station lights](docs/screenshots/jita-undock.png)

## Screenshots

| Jita IV Moon 4 | Upwell Keepstar |
|---|---|
| ![Jita IV Moon 4](docs/screenshots/jita-moon4.png) | ![Upwell Keepstar](docs/screenshots/keepstar.png) |

| Shattered Throne (Titan Doomsday) | Dreadbomb (Keepstar Siege) |
|---|---|
| ![Shattered Throne Titan Doomsday](docs/screenshots/shattered-throne.png) | ![Dreadbomb Keepstar Siege](docs/screenshots/dreadbomb.png) |

| Moon Fracture (Rorqual Mining Belt) | Pochven Pilgrimage (Zirnitra Conduit) |
|---|---|
| ![Moon Fracture Rorqual Mining Belt](docs/screenshots/moon-fracture.png) | ![Pochven Pilgrimage Zirnitra Conduit](docs/screenshots/pochven-pilgrimage.png) |

| Amarr Abaddon | Gallente cruiser patrol |
|---|---|
| ![Amarr Abaddon](docs/screenshots/abaddon.png) | ![Gallente cruiser patrol](docs/screenshots/gallente-cruiser.png) |

| Obelisk with ORE repair drones | EVE Photon Settings UI (Live 3D Preview) |
|---|---|
| ![Obelisk with ORE repair drones](docs/screenshots/obelisk-ore.png) | ![EVE Photon Settings UI with live 3D DirectX 11 preview](docs/screenshots/settings-ui.png) |

## Requirements

- Windows 10 or Windows 11 with a DirectX 11 GPU
- A local EVE Online installation with `ResFiles` and `tq/resfileindex.txt` (SharedCache, Steam, or standalone path such as `E:\EVE`)

## Install

1. Download `EveScreensaver.scr` from the [Releases](https://github.com/cyberbalsa/eve-screensaver/releases) page.
2. Right-click `EveScreensaver.scr` and select Install, or copy it into `C:\Windows\System32\`.
3. Open Windows Screen Saver Settings, select EVE Screensaver, and click Settings.
4. Confirm the detected EVE Online folder or browse to your install directory. EVE Screensaver checks `E:\EVE`, `C:\EVE`, `%LOCALAPPDATA%\CCP\EVE\SharedCache`, and common Steam paths on first launch.

Settings are stored in `%LOCALAPPDATA%\EveScreensaver\settings.json`.

## Features and configuration

EVE Screensaver ships with 54 scenes grouped into four playlists (New Eden with all 54 scenes, Station traffic with 14 docking, stargate, and shipyard scenes, Capital & Fleet with 26 titan, mining, and exploration scenes, and Fleet battles with 14 capital clashes, Doomsday strikes, dreadbombs, and pirate raids) plus a custom scene picker. The EVE Photon-themed Settings dialog (`/c`) includes a live embedded 16:9 DirectX 11 3D preview viewport for browsing scenes, stepping `Prev`/`Next`, pausing, and rerolling SKINs in place, alongside controls for scene duration (24, 40, 60, or 90 seconds), frame rate cap (30, 50, 60, 100, 120, or uncapped), render scale (Balanced, Native, or Supersampled), shuffle order, multi-monitor mode, and per-shot ship and SKIN randomization.

When randomization is enabled (the default), each time a scene starts it rolls a deterministic per-shot seed that varies ships across same-faction peer classes, applies real EVE Online SKIN faction files from your local install (Imperial Navy, Sarum, Kador, Khanid, Caldari Navy, Kaalakiota, Ishukone, Federation Navy, Republic Fleet, Brutor, Black Friday, and pirate/Triglavian liveries), and shifts nebula orientation. Landmark stations, citadels, stargates, and Jita's regional sky stay intact.

On multi-monitor setups, each display gets its own window, swap chain, and independent scene sequence by default, sharing one D3D11 device and EVE asset cache. Turning off independent monitors mirrors the same scene across all screens.

In windowed preview mode (`--play`, `--traffic`, or `--battles`), press Left or Right Arrow to switch scenes, Space to pause, and Esc to exit.

## Command-line options

| Flag | Behavior |
|---|---|
| `/s` | Run fullscreen screensaver across all monitors |
| `/c` | Open the Settings dialog |
| `/p <hwnd>` | Run embedded thumbnail preview in Windows Screen Saver Properties |
| `--play [--shot N] [--seed S]` | Open interactive windowed preview (optionally starting at scene `N` or pinned seed `S`) |
| `--traffic [--seed S]` | Open windowed preview restricted to the 14-scene Station traffic playlist |
| `--battles [--seed S]` | Open windowed preview restricted to the 14-scene Fleet battles playlist |
| `--list-scenes` | Print all 54 scene indices, names, and regions |
| `--test-all-hulls` | Load all EVE `.sm_hi` shaders, verify all unique assets across all 54 scenes, and validate all SKIN factions |
| `--capture <idx> <u> <out.png> [--seed S]` | Render scene `<idx>` at normalized time `<u>` (`0.0` to `1.0`) to a PNG (seed `0` = canonical) |

## Build from source

Requires the Rust toolchain (`x86_64-pc-windows-msvc`) on Windows:

```powershell
.\build.ps1
```

This compiles the release binary and copies it to `Release\EveScreensaver.scr` (about 1.3 MB, no external DLLs). Pass `-Play` to launch a windowed preview right after building, or `-Settings` to open the configuration dialog.

For internals on the EVE file parsers, DX11 pass structure, and Carbon SOF parity details, see [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md). For third-party notices, see [CREDITS.md](CREDITS.md).

## License

Code in this repository is licensed under the MIT License; see [LICENSE](LICENSE). EVE Online assets remain the property of CCP ehf. and are read only from your local EVE Online installation.
