# Architecture

EVE Screensaver is a self-contained Rust + Direct3D 11 application organized into four top-level modules:

- `src/eve/`: Pure-Rust readers for EVE Online's on-disk asset formats.
- `src/gfx/`: Direct3D 11 device, shader loader, asset cache, and HDR multi-pass renderer.
- `src/scenes/`: 24 EVE Online scenes and station traffic choreography.
- `src/win/` and `src/settings.rs`: Windows screensaver host (`/s`, `/p`, `/c`), multi-monitor management, Win32 Settings dialog, and JSON configuration persistence.

## EVE Online runtime asset loading (`src/eve/`)

EVE Screensaver never extracts or redistributes EVE files. At startup, `EveInstall::open` (`src/eve/mod.rs`) indexes `tq/resfileindex.txt` and `tq/resfileindex_Windows.txt` (over 140,000 `res:/...` paths) into an in-memory map pointing directly at hashed files inside `ResFiles/`.

### Parsers

- `src/eve/black.rs`: Decodes CCP Trinity `.black` binary files (string table, comment table, typed object graph, `ATTR_BINARY` index buffers, `StridedBlob` instance streams, `ConstParamArray`, `EveChildModifierSRT`, `EveSOFDataHullDecalSet*`, `EveSOFDataLogoSet*`, `EveSOFDataFactionVisibilityGroupSet`, `EveSOFDataFactionChild`, and cross-subtree shared back-references).
- `src/eve/gr2.rs`: Decodes Granny2 v7 `.gr2` mesh files directly in Rust, including Oodle1 and BitKnit2 section decompression, vertex stream extraction (positions, spherical tangent/normal frames, UVs, material groups), and index buffers.
- `src/eve/sm_hi.rs`: Parses EVE Online's compiled DirectX 11 shader container format (`.sm_hi` v15), extracting DXBC vertex and pixel shader bytecode, constant buffer parameter names/offsets, and texture slot bindings.
- `src/eve/dds.rs`: Uploads `.dds` 2D textures and cubemaps (BC1-BC7, BC6H HDR cubemaps, mip chains) straight into `ID3D11ShaderResourceView`.
- `src/eve/sof.rs`: Assembles ships and stations from Space Object Factory hull + faction `.black` pairs, resolving:
  - Opaque, decal, transparent, additive, and instanced mesh areas with per-faction 4-zone color/material palettes (`EveSOFDataFactionColorSet`, `EveSOFDataPattern`, `EveSOFDataMaterialSet`).
  - Projected hull decals (`decalSets`, including albedo, faction logo, emissive glow, and cylindrical projections).
  - Child FX hierarchy (`children`, `EveSOFDataFactionChild` visibility defaults and `visibilityGroup` filters, `useSRT`/`staticTransform` with Carbon's `DeclaredPlacement` root override, and `EveChildModifierSRT`).
  - Blinking beacons (`spriteSets` / `spriteLineSets`), holographic banners (`planeSets`), spotlights, and booster locators.

## Direct3D 11 rendering pipeline (`src/gfx/`)

`Studio` (`src/gfx/renderer.rs`) owns a single `ID3D11Device` and `ID3D11DeviceContext`, the compiled EVE shader library (`src/gfx/eve_shaders.rs`), and the LRU/cached GPU asset store (`src/gfx/assets.rs`). Each display window gets its own `Renderer` with dedicated swap chain and offscreen render targets so multi-monitor setups share GPU meshes, textures, and shaders without duplicating VRAM.

### Real EVE `.sm_hi` shaders

`EveShaderLibrary` loads EVE's compiled DX11 V5 PBR shaders straight from the user's install (`quadv5`, `quaddetailv5`, `quadheatv5`, `quadheatdetailv5`, `quadglassv5`, `quadsailsv5`, `quadinstancedv5`) and feeds them their native constant buffer layouts:

- Vertex `CB1` (`PerFrame`): view-projection, inverse view, camera world position, time.
- Vertex `CB3` (`PerObject`): world and previous-world row matrices for TAA velocity.
- Pixel `CB0` (`PerMaterial`): populated dynamically by parameter name from `.sm_hi` reflection metadata (material zone colors, roughness/metalness, glow, Fresnel, tiling).
- Pixel `CB2` and `CB4` (`PerFrame` / `EveSpaceScenePerFrame`): view matrices (`ViewInverseTransposeMat`, `ViewMat`), sun direction and color, prefiltered reflection intensity (`ReflectionIntensity`), spherical harmonic ambient lighting (`ShLighting[0..2]`), viewport/screen dimensions, and prefiltered 7-mip reflection cubemaps (`*_cube_refl.dds`).

### Per-frame passes

1. **Directional shadow map**: 2048x2048 depth-only pass from the primary star direction.
2. **Reverse-Z depth and normal prepass**: Full-resolution depth (`D32_FLOAT`, reversed `1 -> 0` for planetary scale precision), view-space normals, and screen-space motion vectors.
3. **Shadow PCF + SSAO**: Percentage-closer shadow filtering and screen-space ambient occlusion.
4. **EVE PBR geometry pass**: Draws all opaque and instanced ship/station sections using EVE's `.sm_hi` shaders into an HDR `R16G16B16A16_FLOAT` buffer.
5. **Background, starfield, and planets**: Renders region nebula cubemaps (`*_cube.dds`), procedural starfield, solar disc with corona and anamorphic blue streak, and lit planets/moons with atmospheric scattering and city/moonbase lights.
6. **Transparent, emissive, and Carbon FX pass**: Hull decals, translucent shields (such as Jita's `HangarShield`), holographic `planeSets`, child FX, blinking beacons, engine boosters, warp/engine trails, and ORE repair beams.
7. **Volumetric light shafts**: Screen-space radial occlusion pass anchored on the sun.
8. **Temporal anti-aliasing (TAA)**: Catmull-Rom history resampling with neighborhood variance clamping and velocity reprojection.
9. **Bloom and tonemapping**: 6-level downsample/upsample bloom pyramid followed by CCP's Uncharted 2 filmic tonemapping curve (`A=0.125, B=0.25, C=0.10, D=0.15, E=0.021, F=0.30`), subtle vignette, and sRGB output to the DXGI flip-discard swap chain.

## Scenes (`src/scenes/`)

All 24 scenes live in `src/scenes/shots.rs`, paired with cubic Bezier station traffic lanes in `src/scenes/traffic.rs`:

| # | Scene | Region / Subject |
|---|---|---|
| 00 | Golden hour | Amarr space (Abaddon) |
| 01 | Bastion | Amarr station |
| 02 | Solar tide | The inner system (Stratios & Asteros) |
| 03 | Burning sky | Caldari patrol |
| 04 | Undercurrent | Gallente patrol |
| 05 | Night watch | Minmatar patrol |
| 06 | Red shift | The outer system |
| 07 | Trade winds | Jita IV - Moon 4 |
| 08 | Sanctuary | Upwell Keepstar |
| 09 | Apotheosis | Amarr (Avatar) |
| 10 | Silent running | The Forge (Leviathan) |
| 11 | Survey | Sisters of EVE (Stratios) |
| 12 | Lagrange | Gallente space (Nyx) |
| 13 | The long dark | Angel Cartel (Machariel) |
| 14 | Convergence | Pochven (Triglavian) |
| 15 | Ember sea | Minmatar space (Ragnarok) |
| 16 | Moon four | Jita IV - Caldari Navy |
| 17 | Two towers | Upwell Keepstar |
| 18 | Departure window | Jita IV - Main undock |
| 19 | In formation | Keepstar - Flight deck |
| 20 | Convoy | Jita IV - Charon departure |
| 21 | Final approach | Upwell Keepstar - Inbound |
| 22 | The yards | Caldari construction yard |
| 23 | Service call | Obelisk - ORE drones |

## Multi-monitor Windows host (`src/win/`)

`src/win/mod.rs` enables Per-Monitor V2 DPI awareness, enumerates attached displays via `EnumDisplayMonitors`, and creates one topmost borderless window per monitor in `/s` mode (or a child window inside the supplied parent `HWND` for `/p`). When `independent` is enabled in `settings.json`, each monitor runs its own scene cursor and staggered progress offset; mouse movement past a small threshold or any keypress exits cleanly after a short startup grace period.

`src/win/config_ui.rs` implements the native Win32 `/c` Settings dialog (folder picker, EVE path validation, playlist/custom scene checklist, duration, FPS cap, render quality, shuffle, and independent-monitor toggle).
