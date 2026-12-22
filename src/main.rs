#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod eve;
mod gfx;
mod scenes;
mod settings;
mod win;

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};

use eve::EveInstall;
use gfx::renderer::{Renderer, Studio};
use scenes::shots::SHOTS;
use settings::{
    PLAYLIST_FLEET_BATTLES, PLAYLIST_STATION_TRAFFIC, Settings, resolve_eve_cache_root,
};
use win::config_ui::show_settings_dialog;
use win::{RunMode, show_error_box};

fn attach_parent_console_if_cli() {
    #[cfg(windows)]
    unsafe {
        use windows::Win32::System::Console::{ATTACH_PARENT_PROCESS, AttachConsole};
        let _ = AttachConsole(ATTACH_PARENT_PROCESS);
    }
}

fn parse_preview_hwnd(args: &[String]) -> Option<isize> {
    for (i, a) in args.iter().enumerate() {
        let low = a.to_ascii_lowercase();
        if low == "/p" || low == "-p" {
            if let Some(next) = args.get(i + 1) {
                return next.parse::<isize>().ok();
            }
        } else if let Some(rest) = low.strip_prefix("/p:").or_else(|| low.strip_prefix("-p:")) {
            return rest.parse::<isize>().ok();
        }
    }
    None
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let is_cli_tool = args.iter().any(|a| {
        matches!(
            a.to_ascii_lowercase().as_str(),
            "--capture" | "--test-all-hulls" | "--inspect-hull" | "--list-scenes" | "--help" | "-h"
        )
    });
    if is_cli_tool {
        attach_parent_console_if_cli();
    }

    if let Err(err) = dispatch(&args) {
        if is_cli_tool {
            eprintln!("ERROR: {err:#}");
            std::process::exit(1);
        } else {
            show_error_box("EVE Screensaver", &format!("{err:#}"));
        }
    }
}

fn parse_seed_arg(args: &[String]) -> Result<Option<u64>> {
    if let Some(pos) = args.iter().position(|a| a.eq_ignore_ascii_case("--seed")) {
        let raw = args.get(pos + 1).context("Usage: --seed <N>")?;
        let val = raw
            .parse::<u64>()
            .with_context(|| format!("Invalid --seed value '{raw}' (expected unsigned integer)"))?;
        return Ok(Some(val));
    }
    Ok(None)
}

fn dispatch(args: &[String]) -> Result<()> {
    if args.iter().any(|a| a == "--help" || a == "-h") {
        let mut hulls = std::collections::HashSet::new();
        for shot in SHOTS {
            let scene = (shot.build)(0.35);
            for actor in &scene.actors {
                if eve::sof::lookup_hull_spec(actor.mesh).is_some() {
                    hulls.insert(actor.mesh);
                }
            }
        }
        println!(
            "EVE Screensaver — DirectX 11 PBR Screen Saver ({} scenes)\n\
             Usage:\n\
               /s                                   Run fullscreen screensaver on all monitors\n\
               /c                                   Open Settings dialog (choose EVE install folder & scenes)\n\
               /p <hwnd>                            Run embedded preview inside Windows Screen Saver Properties\n\
               --play [--shot N] [--seed N]         Run interactive windowed preview (Left/Right/Space/Esc)\n\
               --traffic [--seed N]                 Preview the {}-scene Station Traffic playlist\n\
               --battles [--seed N]                 Preview the {}-scene Fleet Battles playlist\n\
               --capture <idx> <u> <out> [--seed N] Render scene <idx> at progress <u> (0..1) to PNG (seed 0 = canonical)\n\
               --test-all-hulls                     Verify all {} EVE SOF hulls, SKINs & {} scenes load from EVE install\n\
               --list-scenes                        List all {} EVE Online scenes",
            SHOTS.len(),
            PLAYLIST_STATION_TRAFFIC.len(),
            PLAYLIST_FLEET_BATTLES.len(),
            hulls.len(),
            SHOTS.len(),
            SHOTS.len()
        );
        return Ok(());
    }

    if args.iter().any(|a| a == "--list-scenes") {
        for (i, s) in SHOTS.iter().enumerate() {
            println!("{:02}: {} ({})", i, s.name, s.region);
        }
        return Ok(());
    }

    if args.iter().any(|a| a == "--test-all-hulls") {
        return run_test_all_hulls();
    }

    if let Some(pos) = args.iter().position(|a| a == "--inspect-hull") {
        let key = args.get(pos + 1).context("Usage: --inspect-hull <key>")?;
        return run_inspect_hull(key);
    }

    let seed_override = parse_seed_arg(args)?;

    if let Some(pos) = args.iter().position(|a| a == "--capture") {
        let idx: usize = args
            .get(pos + 1)
            .context("Usage: --capture <shot_idx> <u> <out.png> [--seed N]")?
            .parse()?;
        let u: f32 = args
            .get(pos + 2)
            .context("Usage: --capture <shot_idx> <u> <out.png> [--seed N]")?
            .parse()?;
        let out = PathBuf::from(
            args.get(pos + 3)
                .context("Usage: --capture <shot_idx> <u> <out.png> [--seed N]")?,
        );
        return run_capture(idx, u, seed_override.unwrap_or(0), &out);
    }

    let settings = Settings::load();

    if let Some(parent_hwnd) = parse_preview_hwnd(args) {
        return win::run(&settings, RunMode::Preview(parent_hwnd), None, seed_override);
    }

    if args.iter().any(|a| a.eq_ignore_ascii_case("/s") || a.eq_ignore_ascii_case("-s")) {
        return win::run(&settings, RunMode::Screensaver, None, seed_override);
    }

    if args.iter().any(|a| a.eq_ignore_ascii_case("--traffic")) {
        return win::run(
            &settings,
            RunMode::Windowed,
            Some(PLAYLIST_STATION_TRAFFIC.to_vec()),
            seed_override,
        );
    }

    if args.iter().any(|a| a.eq_ignore_ascii_case("--battles")) {
        return win::run(
            &settings,
            RunMode::Windowed,
            Some(PLAYLIST_FLEET_BATTLES.to_vec()),
            seed_override,
        );
    }

    if args.iter().any(|a| a.eq_ignore_ascii_case("--play")) {
        let start_shot = args
            .iter()
            .position(|a| a.eq_ignore_ascii_case("--shot"))
            .and_then(|p| args.get(p + 1))
            .and_then(|v| v.parse::<usize>().ok());
        let order = start_shot.map(|s| {
            let mut o: Vec<usize> = (0..SHOTS.len()).collect();
            o.rotate_left(s % SHOTS.len());
            o
        });
        return win::run(&settings, RunMode::Windowed, order, seed_override);
    }

    // Default or `/c` (Windows passes `/c` or `/c:<hwnd>` or no args when user clicks Settings / Configure)
    show_settings_dialog()
}

fn open_configured_eve() -> Result<Arc<EveInstall>> {
    let settings = Settings::load();
    let root = resolve_eve_cache_root(Path::new(&settings.eve_path))
        .with_context(|| format!("No valid EVE Online install at '{}'", settings.eve_path))?;
    Ok(Arc::new(EveInstall::open(&root)?))
}

fn run_test_all_hulls() -> Result<()> {
    let install = open_configured_eve()?;
    println!("Loaded EVE Online install ({} indexed resources)", install.len());
    let studio = Studio::new(install.clone())?;
    println!(
        "Loaded {} real EVE Online .sm_hi PBR shaders cleanly!",
        studio.eve_shaders.shaders.len()
    );

    let mut checked = std::collections::HashSet::new();
    for (idx, shot) in SHOTS.iter().enumerate() {
        let scene = crate::scenes::build_shot(idx, 0.35, 0);
        for key in scene.required_assets() {
            if checked.insert(key.clone()) {
                let asset = studio
                    .assets
                    .get(&key)
                    .with_context(|| format!("Failed loading asset '{key}' for scene {idx} ({})", shot.name))?;
                if !asset.sections.is_empty() {
                    println!(
                        "  [OK] hull {:<10} verts={:<6} indices={:<7} sections={:<2} beacons={:<3} displays={:<2} tex={}",
                        key,
                        asset.vertex_count,
                        asset.index_count,
                        asset.sections.len(),
                        asset.beacon_count,
                        asset.displays.len(),
                        asset.textures.len()
                    );
                }
            }
        }
    }

    let mut verified_skins = std::collections::HashSet::new();
    for pool in crate::scenes::variant::all_skin_factions() {
        for &skin in *pool {
            if verified_skins.insert(skin) {
                let fac_path = format!("res:/dx9/model/spaceobjectfactory/factions/{skin}.black");
                if !install.exists(&fac_path) {
                    bail!("Missing EVE SKIN faction resource '{fac_path}' (SKIN '{skin}')");
                }
            }
        }
    }
    println!(
        "Verified all {} EVE Online SKIN faction .black files exist in install!",
        verified_skins.len()
    );

    const SAMPLE_SKINS: &[&str] = &[
        "ab2@sarum",
        "raven@caldarinavy",
        "nyx@gallentenavy",
        "ragnarok@justice",
        "stratios@blackfriday_2023_soe",
        "vigil@blackfriday_2021_triglavian",
    ];
    for &key in SAMPLE_SKINS {
        let asset = studio
            .assets
            .get(key)
            .with_context(|| format!("Failed loading skinned hull asset '{key}'"))?;
        println!(
            "  [OK] skin {:<36} verts={:<6} indices={:<7} sections={:<2} beacons={:<3} displays={:<2} tex={}",
            key,
            asset.vertex_count,
            asset.index_count,
            asset.sections.len(),
            asset.beacon_count,
            asset.displays.len(),
            asset.textures.len()
        );
    }

    println!(
        "ALL {} unique EVE Online assets across all {} scenes + {} SKIN factions ({} sample hull@skin loads) verified with ZERO errors!",
        checked.len(),
        SHOTS.len(),
        verified_skins.len(),
        SAMPLE_SKINS.len()
    );
    Ok(())
}

fn run_inspect_hull(key: &str) -> Result<()> {
    let install = open_configured_eve()?;
    let (hull, faction) = eve::sof::lookup_hull_spec(key)
        .with_context(|| format!("Unknown hull key '{key}'"))?;
    let hull_path = format!("{}hulls/{hull}.black", eve::sof::SOF_ROOT);
    let fac_path = format!("{}factions/{faction}.black", eve::sof::SOF_ROOT);
    let h = eve::black::parse_black(&install.read_bytes(&hull_path)?)?;
    let f = eve::black::parse_black(&install.read_bytes(&fac_path)?)?;
    let gr2_path = h.get_str("geometryResFilePath");
    let mesh = eve::gr2::parse_gr2(&install.read_bytes(gr2_path)?)?;
    println!("=== HULL {key} ({hull} / {faction}) ===");
    println!("  GR2: {gr2_path} verts={} indices={} groups={}", mesh.positions.len(), mesh.indices.len(), mesh.groups.len());
    for (gi, g) in mesh.groups.iter().enumerate() {
        println!("    group[{gi}]: start={} count={} mat={}", g.0, g.1, g.2);
    }
    for arr_name in ["opaqueAreas", "decalAreas", "transparentAreas", "additiveAreas", "distortionAreas", "depthAreas"] {
        let arr = h.get_obj_array(arr_name);
        if !arr.is_empty() {
            println!("  {arr_name} ({}):", arr.len());
            for a in arr {
                let texs: Vec<String> = a.get_obj_array("textures").iter().map(|t| {
                    let p = t.get_str("resFilePath");
                    format!("{}={}", t.get_str("name"), if install.exists(p) { "OK" } else { "MISSING" })
                }).collect();
                println!("    name='{}' idx={} cnt={} type={} shader='{}' tex=[{}]",
                    a.get_str("name"), a.get_i32("index", -1), a.get_i32("count", 1),
                    a.get_i32("areaType", 0), a.get_str("shader"), texs.join(", "));
            }
        }
    }
    println!("  instancedMeshes: {}", h.get_obj_array("instancedMeshes").len());
    for im in h.get_obj_array("instancedMeshes").iter().take(6) {
        let texs: Vec<String> = im.get_obj_array("textures").iter().map(|t| t.get_str("name").to_string()).collect();
        println!("    inst '{}' n={} shader='{}' tex=[{}]", im.get_str("name"), im.get_instances("instances").len(), im.get_str("shader"), texs.join(","));
    }
    println!("  planeSets ({}):", h.get_obj_array("planeSets").len());
    for ps in h.get_obj_array("planeSets") {
        let l1 = ps.get_str("layer1MapResPath");
        let _l2 = ps.get_str("layer2MapResPath");
        let m = ps.get_str("maskMapResPath");
        let items = ps.get_obj_array("items");
        let first_info = items.first().map(|it| {
            format!("col={:?} ct={} int={:.2} idx={} scl={:?}",
                it.get_vec4("color"), it.get_i32("colorType", -1), it.get_f32("intensity", -1.0),
                it.get_i32("maskMapAtlasIndex", -1), it.get_vec3("scaling"))
        }).unwrap_or_default();
        println!("    plane '{}' items={} atlas={} usage={} l1={} m={} | {}",
            ps.get_str("name"), items.len(), ps.get_i32("atlasSize", 0), ps.get_i32("usage", 0),
            install.exists(l1), install.exists(m), first_info);
    }
    for k in ["spriteSets", "spriteLineSets", "spotlightSets", "lightSets", "hazeSets", "banners", "bannerSets", "decalSets", "children", "childSets"] {
        let arr = h.get_obj_array(k);
        if !arr.is_empty() {
            let total_items: usize = arr.iter().map(|s| s.get_obj_array("items").len() + s.get_obj_array("banners").len()).sum();
            println!("  {k}: sets={} items={}", arr.len(), total_items);
            if matches!(k, "children" | "banners" | "hazeSets" | "decalSets") {
                for s in arr.iter().take(5) {
                    println!("    {k} obj fields={:?}", s.fields.keys().collect::<Vec<_>>());
                }
            }
        }
    }
    if let Some(cs) = f.get_obj("colorSet") {
        for ck in ["Primary", "PrimaryLight", "SecondaryLight", "Reactor", "PrimaryHologram", "SecondaryHologram", "PrimaryForcefield", "PrimaryBanner", "PrimarySpotlight"] {
            if let Some(v) = cs.get_vec4(ck) {
                println!("  colorSet.{ck} = [{:.2}, {:.2}, {:.2}, {:.2}]", v[0], v[1], v[2], v[3]);
            }
        }
    }
    println!("  faction.planeSets ({}):", f.get_obj_array("planeSets").len());
    for fp in f.get_obj_array("planeSets").iter().take(6) {
        println!("    group={} color={:?}", fp.get_i32("groupIndex", -1), fp.get_vec4("color"));
    }
    for ch in h.get_obj_array("children") {
        let rp = ch.get_str("redFilePath");
        let bp = if rp.to_ascii_lowercase().ends_with(".red") { format!("{}.black", &rp[..rp.len()-4]) } else { rp.to_string() };
        println!(
            "  child '{}' red='{}' t={:?} r={:?} s={:?}",
            ch.get_str("name"), bp, ch.get_vec3("translation"), ch.get_vec4("rotation"), ch.get_vec3("scaling")
        );
        if let Ok(raw) = install.read_bytes(&bp) {
            match eve::black::parse_black(&raw) {
                Ok(root) => {
                    println!(
                        "    ROOT type='{}' name='{}' useSRT={:?} static={:?} t={:?} r={:?} s={:?} hasLT={} mods={}",
                        root.type_name, root.get_str("name"),
                        root.fields.get("useSRT"), root.fields.get("staticTransform"),
                        root.get_vec3("translation"), root.get_vec4("rotation"), root.get_vec3("scaling"),
                        root.get_mat4("localTransform").is_some(),
                        root.get_obj_array("transformModifiers").len()
                    );
                    fn dump_tree(o: &eve::black::BlackObject, indent: usize, count: &mut usize) {
                        if *count > 40 { return; }
                        *count += 1;
                        let pad = " ".repeat(indent);
                        let geo = o.get_obj("mesh").map(|m| m.get_str("geometryResPath")).unwrap_or("");
                        let mods: Vec<String> = o.get_obj_array("transformModifiers").iter().map(|m| {
                            format!("{}(t={:?})", m.type_name, m.get_vec3("translation"))
                        }).collect();
                        let lt = o.get_mat4("localTransform").map(|m| format!("LT_t=[{:.1},{:.1},{:.1}]", m[3][0], m[3][1], m[3][2])).unwrap_or_default();
                        println!(
                            "{pad}- {} '{}' disp={} useSRT={} stat={} t={:?} s={:?} {lt} mods={:?} geo='{}'",
                            o.type_name, o.get_str("name"), o.get_bool("display", true),
                            o.get_bool("useSRT", true), o.get_bool("staticTransform", false),
                            o.get_vec3("translation"), o.get_vec3("scaling"), mods, geo
                        );
                        if let Some(mesh) = o.get_obj("mesh") {
                            for ak in ["opaqueAreas", "transparentAreas", "additiveAreas"] {
                                for a in mesh.get_obj_array(ak) {
                                    if let Some(ef) = a.get_obj("effect") {
                                        let res: Vec<String> = ef.get_obj_array("resources").iter().map(|r| format!("{}={}", r.get_str("name"), r.get_str("resourcePath"))).collect();
                                        println!("{pad}    [{ak}] fx='{}' res=[{}]", ef.get_str("effectFilePath"), res.join(", "));
                                    }
                                }
                            }
                        }
                        for c in o.get_obj_array("objects") {
                            dump_tree(c, indent + 2, count);
                        }
                    }
                    let mut cnt = 0;
                    dump_tree(&root, 4, &mut cnt);
                }
                Err(e) => println!("    PARSE ERR: {e:#}"),
            }
        }
    }
    println!("  decalSets ({}):", h.get_obj_array("decalSets").len());
    for ds in h.get_obj_array("decalSets") {
        let items = ds.get_obj_array("items");
        println!("    decalSet '{}' vis='{}' items={}", ds.get_str("name"), ds.get_str("visibilityGroup"), items.len());
        for it in items.iter().take(8) {
            let texs: Vec<String> = it.get_obj_array("textures").iter().map(|t| format!("{}={}", t.get_str("name"), t.get_str("resFilePath"))).collect();
            let ib_cnt: usize = it.get_obj_array("indexBuffers").first().map(|b| match b.fields.get("indexBuffer") { Some(eve::black::BlackValue::IndexBuffer(v)) => v.len(), _ => 0 }).unwrap_or(0);
            println!("      item '{}' usage={} glowCt={} meshIdx={} ib0={} pos={:?} scl={:?} tex=[{}]",
                it.get_str("name"), it.get_i32("usage", 0), it.get_i32("glowColorType", 0),
                it.get_i32("meshIndex", -1), ib_cnt, it.get_vec3("position"), it.get_vec3("scaling"), texs.join(", "));
        }
    }
    if let Some(at) = f.get_obj("areaTypes") {
        for (k, v) in &at.fields {
            if let eve::black::BlackValue::Obj(z) = v {
                println!("  areaTypes.{k}: colorType={} m1='{}' m2='{}' m3='{}' m4='{}'",
                    z.get_i32("colorType", -1), z.get_str("material1"), z.get_str("material2"), z.get_str("material3"), z.get_str("material4"));
            }
        }
    }
    let built = eve::sof::build_sof_hull(&install, hull, faction)?;
    println!("  BUILT: verts={} indices={} sections={} beacons={} displays={} child_fx={} tex={}",
        built.vertices.len(), built.indices.len(), built.sections.len(), built.beacons.len(),
        built.displays.len(), built.child_fx.len(), built.textures.len());
    Ok(())
}

static CAPTURE_SHOT: AtomicUsize = AtomicUsize::new(0);
static CAPTURE_SEED: AtomicU64 = AtomicU64::new(0);

fn build_capture_scene(u: f32) -> scenes::Scene {
    crate::scenes::build_shot(
        CAPTURE_SHOT.load(Ordering::SeqCst),
        u,
        CAPTURE_SEED.load(Ordering::SeqCst),
    )
}

fn run_capture(shot_idx: usize, u: f32, seed: u64, out_path: &Path) -> Result<()> {
    let shot = SHOTS
        .get(shot_idx)
        .with_context(|| format!("Shot index {shot_idx} out of range (0..{})", SHOTS.len()))?;
    let install = open_configured_eve()?;
    let studio = Studio::new(install)?;
    let mut renderer = Renderer::new(&studio, 1600, 900, true)?;
    CAPTURE_SHOT.store(shot_idx, Ordering::SeqCst);
    CAPTURE_SEED.store(seed, Ordering::SeqCst);
    renderer.capture_png(&studio, build_capture_scene, u, out_path)?;
    println!(
        "Captured scene {:02} '{}' ({}) at u={:.2} (seed={}) -> {}",
        shot_idx,
        shot.name,
        shot.region,
        u,
        seed,
        out_path.display()
    );
    Ok(())
}
