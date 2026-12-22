use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::traffic::{Lane, PortTraffic};
use crate::scenes::{Actor, Beam, BeamStyle, BurstStyle, Scene, Viewpoint, euler_yxz};

fn smoothstep(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

fn aim_rot(dir: Vec3, roll: f32) -> Vec3 {
    let d = dir.normalize_or_zero();
    if d.length_squared() < 1e-6 {
        return Vec3::new(0.0, 0.0, roll);
    }
    Vec3::new(-d.y.clamp(-1.0, 1.0).asin(), d.x.atan2(d.z), roll)
}

#[allow(clippy::too_many_arguments)]
fn add_ship_aimed(
    s: &mut Scene,
    mesh: &'static str,
    pos: Vec3,
    size: f32,
    forward: Vec3,
    roll: f32,
    glow: f32,
    throttle: f32,
) {
    let rot = aim_rot(forward, roll);
    let world = Mat4::from_translation(pos) * euler_yxz(rot) * Mat4::from_scale(Vec3::splat(size));
    s.actors.push(Actor {
        mesh,
        skin: None,
        world,
        glow,
        colour: Vec3::ONE,
        casts: size > 1.8,
        surface: None,
        throttle,
        bend: Vec3::ZERO,
    });
}

#[allow(clippy::too_many_arguments)]
fn add_ship_rot(
    s: &mut Scene,
    mesh: &'static str,
    pos: Vec3,
    size: f32,
    rot: Vec3,
    glow: f32,
    throttle: f32,
    bend: Vec3,
) {
    let world = Mat4::from_translation(pos) * euler_yxz(rot) * Mat4::from_scale(Vec3::splat(size));
    s.actors.push(Actor {
        mesh,
        skin: None,
        world,
        glow,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle,
        bend,
    });
}

pub fn avatar(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-130.0, 54.0, 194.0).lerp(Vec3::new(46.0, 14.0, 154.0), u), Vec3::ZERO, 39.0, -0.22 + 0.34 * u),
        sun: Vec3::new(-0.44, 0.24, -1.0),
        sunlight: Vec3::new(10.6, 5.74, 1.95),
        sun_glare: 0.83,
        disc: 0.116,
        ambient: Vec3::new(0.148, 0.164, 0.279),
        bounce: Vec3::new(0.097, 0.116, 0.175),
        fill_axis: Vec3::new(0.43, -0.3, 0.84),
        sky: "a01",
        sky_tint: Vec3::new(0.63, 0.64, 0.74),
        sky_yaw: 0.45,
        stars: 1.06,
        exposure: 1.07,
        bloom: 0.147,
        seconds: u * 47.0,
        shadow_size: 115.0,
        ..Default::default()
    };
    s.add("avatar", Vec3::new(3.0, -7.0, 0.0), 71.0, Vec3::new(0.02, -1.35, 0.17), 4.0);
    s.add("ab2", Vec3::new(39.0 - 29.0 * u, 16.0, -32.0), 14.0, Vec3::new(0.01, -1.33, 0.09), 4.0);
    s.add("af1", Vec3::new(53.0 - 55.0 * u, -3.0, 55.0), 4.4, Vec3::new(-0.02, -1.27, 0.05), 6.0);
    s.light(Vec3::new(-29.0, 12.0, 16.0), 49.0, Vec3::new(0.86, 0.63, 0.32));
    s.light(Vec3::new(55.0, -6.0, -20.0), 56.0, Vec3::new(0.1, 0.32, 0.79));
    s
}

pub fn leviathan(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(108.0, 39.0, 94.0).lerp(Vec3::new(164.0, 24.0, -25.0), u), Vec3::new(4.0, 4.0, 20.0).lerp(Vec3::new(6.0, 0.0, -12.0), u), 39.0, -0.24 + u * 0.21),
        sun: Vec3::new(-0.88, 0.27, 0.4),
        sunlight: Vec3::new(5.2, 7.75, 11.4),
        spectral_type: "white",
        sun_glare: 0.63,
        ambient: Vec3::new(0.169, 0.236, 0.343),
        bounce: Vec3::new(0.23, 0.39, 0.61),
        fill_axis: Vec3::new(0.87, 0.21, -0.32),
        sky: "c02",
        sky_tint: Vec3::new(0.55, 0.64, 0.87),
        sky_yaw: 0.279,
        stars: 1.35,
        exposure: 1.18,
        bloom: 0.144,
        seconds: u * 45.0,
        ..Default::default()
    };
    s.add("leviathan", Vec3::ZERO, 76.0, Vec3::new(0.0, 0.04, 0.03), 5.26);
    s.light(Vec3::new(28.0, 25.0, 34.0), 53.0, Vec3::new(0.34, 1.46, 2.7));
    s.light(Vec3::new(26.0, -8.0, -29.0), 43.0, Vec3::new(1.56, 0.62, 0.24));
    s.planet("tundra", Vec3::new(-4310.0, -4340.0, 710.0), 3440.0, Vec3::new(-0.29, 1.28 + 0.067 * u, -0.52), Some(Vec3::new(0.08, 0.33, 0.78)), Some(Vec3::new(0.54, 0.71, 0.95)), 0.8);
    s.add("raven", Vec3::new(42.0, -6.0, 59.0 * u - 37.0), 8.0, Vec3::new(0.06, 0.06, -0.13), 4.1);
    s.add("escort1", Vec3::new(44.0, -1.0, 68.0 * u - 43.0), 3.0, Vec3::new(0.05, 0.04, -0.11), 3.0);
    s.add("escort1", Vec3::new(51.0, -5.0, 66.0 * u - 46.0), 3.0, Vec3::new(0.05, 0.04, -0.11), 3.0);
    s
}

pub fn nyx(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(119.0, 97.0, 146.0).lerp(Vec3::new(-66.0, 68.0, 132.0), u), Vec3::ZERO, 40.0, 0.09 - u * 0.32),
        sun: Vec3::new(0.63, 0.32, -0.58),
        sunlight: Vec3::new(6.1, 7.9, 10.3),
        sun_glare: 0.71,
        ambient: Vec3::new(0.18, 0.22, 0.42),
        bounce: Vec3::new(0.37, 0.21, 0.15),
        fill_axis: Vec3::new(-0.48, 0.14, 0.52),
        sky: "g01",
        sky_tint: Vec3::new(0.66, 0.67, 0.8),
        sky_yaw: 0.45,
        stars: 0.43,
        exposure: 1.08,
        bloom: 0.138,
        seconds: u * 39.0,
        ..Default::default()
    };
    s.add("nyx", Vec3::new(2.0, 1.0, 0.0), 63.0, Vec3::new(0.014, -1.25, -0.06), 3.5);
    s.planet("cinder", Vec3::new(-2730.0, -3702.0, -4748.0), 3010.0, Vec3::new(0.15, -0.4 + u * 0.075, 0.65), Some(Vec3::new(0.59, 0.17, 0.056)), Some(Vec3::new(1.0, 0.72, 0.65)), 1.0);
    s
}

pub fn ragnarok(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-125.0, -9.0, 158.0).lerp(Vec3::new(31.0, 50.0, 141.0), u), Vec3::new(-7.0, 0.0, 0.0), 39.0, -0.09 + 0.25 * u),
        sun: Vec3::new(-0.87, 0.14, -0.32),
        sunlight: Vec3::new(8.25, 4.77, 2.47),
        sun_glare: 0.65,
        disc: 0.037,
        ambient: Vec3::new(0.261, 0.303, 0.394),
        bounce: Vec3::new(0.273, 0.417, 0.59),
        fill_axis: Vec3::new(0.26, 0.3, 0.89),
        sky: "m01",
        sky_tint: Vec3::new(0.89, 0.82, 0.81),
        sky_yaw: 0.602,
        stars: 1.42,
        exposure: 1.08,
        bloom: 0.126,
        seconds: u * 44.0,
        ..Default::default()
    };
    s.add("ragnarok", Vec3::new(1.0, 4.0, 5.0), 78.0, Vec3::new(0.036, 1.37, -0.24), 5.0);
    s.light(Vec3::new(-36.0, 28.0, 20.0), 48.0, Vec3::new(3.82, 1.71, 0.53));
    s.light(Vec3::new(36.0, 6.0, 22.0), 48.0, Vec3::new(0.38, 1.1, 2.86));
    s.add("mc1", Vec3::new(-48.0 + 61.0 * u, -16.0, 49.0), 11.0, Vec3::new(-0.08, 1.49, -0.23), 3.33);
    s.planet("gas", Vec3::new(3100.0, -2550.0, -4560.0), 2400.0, Vec3::new(0.11, 0.41 + u * 0.069, 0.63), Some(Vec3::new(0.62, 0.19, 0.048)), Some(Vec3::new(0.91, 0.5, 0.41)), 0.94);
    s
}

/// Cynosural — Nullsec Titan Bridge
/// Recon Moa igniting a towering cynosural beacon as an Erebus Titan and Gallente capitals jump in.
pub fn cynosural(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-156.0, -30.0, 206.0).lerp(Vec3::new(98.0, 44.0, 214.0), u),
            Vec3::new(2.0, 6.0, -8.0).lerp(Vec3::new(10.0, 4.0, 4.0), u),
            42.0,
            -0.12 + 0.22 * u,
        ),
        sun: Vec3::new(0.54, 0.36, -0.76),
        sunlight: Vec3::new(3.2, 4.5, 6.8),
        sun_glare: 0.48,
        disc: 0.022,
        spectral_type: "blue",
        ambient: Vec3::new(0.08, 0.14, 0.24),
        bounce: Vec3::new(0.12, 0.24, 0.42),
        fill_axis: Vec3::new(-0.62, -0.18, 0.76),
        sky: "c04",
        sky_tint: Vec3::new(0.68, 0.86, 1.18),
        sky_yaw: 0.26 + 0.02 * u,
        sky_lift: Vec3::new(0.002, 0.006, 0.012),
        stars: 1.48,
        exposure: 1.06,
        bloom: 0.185,
        shadow_center: Vec3::new(10.0, 4.0, -8.0),
        shadow_size: 180.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Recon Moa lighting the Cynosural Field in foreground-left
    let moa_pos = Vec3::new(-44.0, -16.0, 46.0);
    let moa_dir = Vec3::new(0.76, 0.18, -0.62).normalize();
    add_ship_aimed(&mut s, "moa", moa_pos, 11.5, moa_dir, 0.08, 4.4, 0.10);

    // Towering Cyan-White Cynosural WarpPillar + CynoFlare Lighthouse
    let cyno_core = moa_pos + Vec3::new(0.0, 5.0, 0.0);
    let cyno_col = Vec3::new(0.42, 0.96, 1.52);
    let cyno_pulse = 0.88 + 0.14 * (u * TAU * 4.0).sin();

    s.beam(
        cyno_core + Vec3::new(0.0, -155.0, 0.0),
        cyno_core + Vec3::new(0.0, 185.0, 0.0),
        cyno_col,
        2.15 * cyno_pulse,
        3.6,
        0.82,
        0.10,
        BeamStyle::WarpPillar,
    );
    s.beam(
        cyno_core + Vec3::new(0.0, -130.0, 0.0),
        cyno_core + Vec3::new(0.0, 160.0, 0.0),
        Vec3::new(0.84, 0.98, 1.25),
        2.55 * cyno_pulse,
        1.15,
        1.25,
        0.48,
        BeamStyle::WarpPillar,
    );
    s.burst_with_light(
        cyno_core,
        26.0 * cyno_pulse,
        cyno_col,
        2.65,
        u * 1.4,
        BurstStyle::CynoFlare,
        210.0,
        1.35,
    );
    s.burst(
        cyno_core,
        19.0,
        Vec3::new(0.68, 1.05, 1.50),
        1.45,
        (u * 2.8).fract(),
        BurstStyle::ShieldHit,
    );

    // Colossal Gallente Capital Drop gliding out of radiant jump-arrival waves
    let ease_out = |t: f32| -> f32 {
        let k = t.clamp(0.0, 1.0);
        1.0 - (1.0 - k).powi(3)
    };
    let fleet_dir = Vec3::new(0.44, -0.05, 0.90).normalize();

    let erebus_arr = ease_out((u + 0.14) / 1.14);
    let erebus_origin = Vec3::new(-18.0, 10.0, -68.0);
    let erebus_pos = erebus_origin.lerp(Vec3::new(20.0, 6.0, 4.0), erebus_arr);

    let moros_arr = ease_out((u - 0.02) / 0.98);
    let moros_origin = Vec3::new(42.0, -24.0, -62.0);
    let moros_pos = moros_origin.lerp(Vec3::new(68.0, -18.0, 12.0), moros_arr);

    let domi_arr = ease_out((u - 0.08) / 0.92);
    let domi_origin = Vec3::new(56.0, 30.0, -64.0);
    let domi_pos = domi_origin.lerp(Vec3::new(80.0, 22.0, 14.0), domi_arr);

    let mega_arr = ease_out((u - 0.05) / 0.95);
    let mega_origin = Vec3::new(-24.0, -28.0, -78.0);
    let mega_pos = mega_origin.lerp(Vec3::new(4.0, -22.0, -12.0), mega_arr);

    add_ship_aimed(&mut s, "erebus", erebus_pos, 86.0, fleet_dir, -0.08 + 0.06 * u, 4.6, 0.42 + 0.35 * (1.0 - erebus_arr));
    add_ship_aimed(&mut s, "moros", moros_pos, 34.0, fleet_dir, 0.10 - 0.06 * u, 4.4, 0.50 + 0.35 * (1.0 - moros_arr));
    add_ship_aimed(&mut s, "dominix", domi_pos, 21.0, fleet_dir, -0.14 + 0.08 * u, 4.2, 0.55 + 0.35 * (1.0 - domi_arr));
    add_ship_aimed(&mut s, "megathron", mega_pos, 22.0, fleet_dir, 0.16 - 0.08 * u, 4.3, 0.55 + 0.35 * (1.0 - mega_arr));

    // Jump-arrival CynoFlare & expanding ShieldHit shockwaves at each capital entry aperture
    let portals = [
        (erebus_origin + fleet_dir * 12.0, 38.0, 0.00, 1.35),
        (moros_origin + fleet_dir * 8.0, 22.0, 0.16, 1.15),
        (domi_origin + fleet_dir * 8.0, 18.0, 0.28, 1.05),
        (mega_origin + fleet_dir * 8.0, 18.0, 0.22, 1.05),
    ];
    for (i, &(pos, rad, t0, boost)) in portals.iter().enumerate() {
        let wave = (0.42 + 0.58 * (1.0 - smoothstep(t0, t0 + 0.55, u)))
            * (0.85 + 0.15 * (u * TAU * 2.5 + i as f32 * 1.1).sin());
        s.burst(
            pos,
            rad * (0.85 + 0.30 * wave),
            Vec3::new(0.46, 0.98, 1.55),
            2.15 * wave * boost,
            (u * 1.8 + i as f32 * 0.23).fract(),
            BurstStyle::CynoFlare,
        );
        s.burst(
            pos + fleet_dir * 6.0,
            rad * 1.15,
            Vec3::new(0.36, 0.90, 1.48),
            1.55 * wave,
            (u * 2.6 + i as f32 * 0.31).fract(),
            BurstStyle::ShieldHit,
        );
    }

    // Crisp blue-white capital hull lighting from the cyno & jump flash
    s.light(erebus_pos + Vec3::new(-38.0, 12.0, 28.0), 150.0, Vec3::new(0.48, 1.25, 2.25));
    s.light(moros_pos + Vec3::new(-20.0, 10.0, 18.0), 95.0, Vec3::new(0.38, 1.05, 1.85));
    s.light(erebus_origin + Vec3::new(0.0, 18.0, 12.0), 140.0, Vec3::new(0.55, 1.22, 2.15));
    s
}

/// Moon Fracture — Metropolis Rorqual Belt
/// Monumental Rorqual, Orca, Hulks, Ventures, and drones strip-mining a rich asteroid belt over a moon.
pub fn moon_fracture(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-144.0, 48.0, 166.0).lerp(Vec3::new(90.0, 22.0, 152.0), u),
            Vec3::new(-4.0, -2.0, -4.0).lerp(Vec3::new(8.0, -4.0, 4.0), u),
            41.0,
            0.08 - 0.16 * u,
        ),
        sun: Vec3::new(0.76, 0.42, -0.48),
        sunlight: Vec3::new(7.4, 5.2, 3.1),
        sun_glare: 0.72,
        disc: 0.036,
        spectral_type: "amber",
        ambient: Vec3::new(0.18, 0.17, 0.19),
        bounce: Vec3::new(0.24, 0.21, 0.18),
        fill_axis: Vec3::new(-0.56, -0.24, 0.80),
        sky: "m03",
        sky_tint: Vec3::new(1.06, 0.88, 0.72),
        sky_yaw: 0.38 + 0.03 * u,
        sky_lift: Vec3::new(0.008, 0.005, 0.003),
        stars: 1.05,
        exposure: 1.08,
        bloom: 0.155,
        mist: Vec3::new(0.036, 0.028, 0.022),
        density: 0.00048,
        shadow_center: Vec3::new(4.0, -4.0, 0.0),
        shadow_size: 165.0,
        seconds: u * 44.0,
        ..Default::default()
    };

    // Fractured Selene moon looming close behind the belt
    s.planet(
        "selene",
        Vec3::new(-1480.0, -2140.0, -2640.0),
        1860.0,
        Vec3::new(0.24, 1.38 + u * 0.045, -0.18),
        None,
        Some(Vec3::new(0.88, 0.78, 0.68)),
        1.02,
    );

    // Rich asteroid arc: rock_l, rock_m, crystal_l slowly tumbling
    let rocks: [(&'static str, Vec3, f32, Vec3, f32); 9] = [
        ("rock_l", Vec3::new(34.0, -6.0, -14.0), 25.0, Vec3::new(0.3, 0.6, 0.2), 0.12),
        ("crystal_l", Vec3::new(16.0, 8.0, 12.0), 17.5, Vec3::new(-0.2, 1.1, 0.4), -0.15),
        ("rock_l", Vec3::new(56.0, 14.0, 22.0), 22.0, Vec3::new(0.4, -0.8, 0.1), 0.10),
        ("crystal_l", Vec3::new(42.0, -24.0, 18.0), 16.0, Vec3::new(0.1, 2.2, -0.3), 0.18),
        ("rock_m", Vec3::new(4.0, -26.0, -18.0), 14.5, Vec3::new(-0.4, 0.4, 0.6), -0.20),
        ("rock_m", Vec3::new(66.0, -10.0, -26.0), 15.0, Vec3::new(0.2, -1.4, 0.3), 0.16),
        ("crystal_l", Vec3::new(-6.0, 22.0, -24.0), 14.0, Vec3::new(0.5, 0.9, -0.2), -0.14),
        ("rock_l", Vec3::new(82.0, -20.0, -4.0), 24.0, Vec3::new(-0.1, 1.7, 0.5), 0.09),
        ("rock_m", Vec3::new(28.0, 26.0, -34.0), 13.0, Vec3::new(0.3, -0.5, -0.4), 0.19),
    ];
    for &(mesh, pos, size, base_rot, spin) in &rocks {
        s.add(
            mesh,
            pos,
            size,
            base_rot + Vec3::new(spin * 0.4 * u, spin * u, spin * 0.25 * u),
            1.4,
        );
    }

    // Monumental Rorqual & Orca industrial command anchors
    let rorq_pos = Vec3::new(-58.0 + 6.0 * u, 13.0 + 1.5 * (u * PI).sin(), -14.0);
    let rorq_dir = (rocks[0].1 - rorq_pos).normalize();
    add_ship_aimed(&mut s, "rorqual", rorq_pos, 46.0, rorq_dir, -0.06, 4.4, 0.18);

    let orca_pos = Vec3::new(-32.0 + 5.0 * u, -16.0 + 1.2 * (u * PI + 1.0).sin(), 24.0);
    let orca_dir = (rocks[3].1 - orca_pos).normalize();
    add_ship_aimed(&mut s, "orca", orca_pos, 26.0, orca_dir, 0.05, 3.8, 0.22);

    // 3x Hulk mining exhumers + 2x Venture frigates
    let hulks = [
        (Vec3::new(-8.0 + 4.0 * u, 6.0 + 2.0 * (u * TAU).sin(), 30.0 - 4.0 * u), rocks[1].1, 11.5),
        (Vec3::new(10.0 - 3.0 * u, -12.0 + 1.8 * (u * TAU + 1.4).sin(), 36.0 - 5.0 * u), rocks[3].1, 11.0),
        (Vec3::new(2.0 + 5.0 * u, 18.0 + 1.6 * (u * TAU + 2.6).sin(), -6.0 + 3.0 * u), rocks[0].1, 10.8),
    ];
    for (i, &(pos, rock_pos, size)) in hulks.iter().enumerate() {
        let dir = (rock_pos - pos).normalize();
        add_ship_aimed(&mut s, "hulk", pos, size, dir, 0.08 * (u * 3.0 + i as f32).sin(), 3.6, 0.25);
    }

    let ventures = [
        (Vec3::new(-22.0 + 8.0 * u, 26.0 - 3.0 * u, -6.0 + 4.0 * u), rocks[6].1, 6.2),
        (Vec3::new(26.0 - 4.0 * u, -24.0 + 3.0 * (u * PI).sin(), -4.0 + 6.0 * u), rocks[4].1, 5.8),
    ];
    for (i, &(pos, rock_pos, size)) in ventures.iter().enumerate() {
        let dir = (rock_pos - pos).normalize();
        add_ship_aimed(&mut s, "venture", pos, size, dir, -0.14 + 0.18 * (u * 4.0 + i as f32).sin(), 3.4, 0.36);
    }

    // 4x ORE Excavator / Welder drones working the main crystal & rock faces
    let drone_targets = [rocks[1].1, rocks[0].1, rocks[3].1, rocks[2].1];
    let mut drone_positions = [Vec3::ZERO; 4];
    for (k, &rt) in drone_targets.iter().enumerate() {
        let kf = k as f32;
        let ang = u * TAU * 0.75 + kf * 1.55;
        let orbit = Vec3::new(ang.cos() * 14.0, 5.5 * (ang * 1.4).sin(), ang.sin() * 14.0);
        let dpos = rt + orbit;
        let ddir = (rt - dpos).normalize();
        drone_positions[k] = dpos;
        add_ship_aimed(&mut s, "welder", dpos, 2.5, ddir, 0.22 * (u * 5.0 + kf).sin(), 3.2, 0.42);
    }

    // 10+ steady shimmering emerald-cyan Mining lasers + warm golden ore sparks at impact points
    let emerald_a = Vec3::new(0.18, 1.32, 0.94);
    let emerald_b = Vec3::new(0.28, 1.42, 0.72);
    let ore_spark = Vec3::new(1.52, 0.92, 0.28);

    let mining_links: [(Vec3, Vec3, f32, Vec3, f32); 12] = [
        // Rorqual heavy mining/tractor beams
        (rorq_pos + rorq_dir * 18.0 + Vec3::new(0.0, 3.0, 2.0), rocks[0].1 + Vec3::new(-9.0, 3.0, 4.0), 0.34, emerald_a, 0.05),
        (rorq_pos + rorq_dir * 16.0 + Vec3::new(0.0, -3.0, -2.0), rocks[1].1 + Vec3::new(-6.0, 1.0, -3.0), 0.30, emerald_b, 0.22),
        // Orca support beams
        (orca_pos + orca_dir * 10.0 + Vec3::new(0.0, 2.0, 0.0), rocks[3].1 + Vec3::new(-6.0, 2.0, 3.0), 0.26, emerald_a, 0.37),
        // Hulk #1 twin strip miners
        (hulks[0].0 + Vec3::new(2.0, 1.2, -1.5), rocks[1].1 + Vec3::new(-4.0, 2.5, 5.0), 0.22, emerald_b, 0.14),
        (hulks[0].0 + Vec3::new(2.0, -1.2, -1.5), rocks[1].1 + Vec3::new(-3.0, -2.5, 5.5), 0.22, emerald_a, 0.49),
        // Hulk #2 twin strip miners
        (hulks[1].0 + Vec3::new(2.0, 1.0, -1.5), rocks[3].1 + Vec3::new(-5.0, 1.5, 4.5), 0.22, emerald_a, 0.61),
        (hulks[1].0 + Vec3::new(2.0, -1.0, -1.5), rocks[3].1 + Vec3::new(-4.0, -3.0, 3.5), 0.22, emerald_b, 0.77),
        // Hulk #3 twin strip miners
        (hulks[2].0 + Vec3::new(2.5, 1.0, -1.0), rocks[0].1 + Vec3::new(-8.0, 5.5, 5.0), 0.22, emerald_b, 0.31),
        (hulks[2].0 + Vec3::new(2.5, -1.0, -1.0), rocks[2].1 + Vec3::new(-7.0, 1.0, -3.0), 0.22, emerald_a, 0.88),
        // Ventures
        (ventures[0].0 + Vec3::new(1.5, 0.0, -1.5), rocks[6].1 + Vec3::new(-3.0, -1.5, 4.0), 0.16, emerald_a, 0.43),
        (ventures[1].0 + Vec3::new(-1.5, 0.0, -1.5), rocks[4].1 + Vec3::new(4.5, 1.0, 3.5), 0.16, emerald_b, 0.69),
        // Drone #0 bonus strip link
        (drone_positions[0], rocks[1].1 + Vec3::new(3.0, 2.0, 3.0), 0.14, emerald_b, 0.92),
    ];

    for (idx, &(orig, contact, width, col, ph)) in mining_links.iter().enumerate() {
        let shimmer = 0.80 + 0.22 * (u * TAU * 4.5 + ph * TAU).sin();
        s.beam(orig, contact, col, 1.55 * shimmer, width, 0.95, ph, BeamStyle::Mining);
        let spark_env = 0.65 + 0.35 * (u * TAU * 7.0 + idx as f32 * 0.9).sin();
        s.burst(
            contact,
            3.2 + 1.2 * spark_env,
            ore_spark,
            1.45 * spark_env,
            (u * 3.5 + ph).fract(),
            BurstStyle::MuzzleFlash,
        );
    }

    // Remaining 3 drones firing crisp ORE beams onto their rocks
    for k in 1..4 {
        let dpos = drone_positions[k];
        let to = drone_targets[k];
        let dir = (to - dpos).normalize();
        let hit = to - dir * 7.5;
        s.beams.push(Beam::repair(dpos + dir * 1.3, hit, 0.95, k as f32 * 0.27));
        s.burst(hit, 2.4, ore_spark, 1.2, (u * 4.2 + k as f32 * 0.3).fract(), BurstStyle::MuzzleFlash);
    }

    // Warm golden ore glow & emerald industrial illumination
    s.light(rocks[1].1 + Vec3::new(-6.0, 4.0, 12.0), 58.0, Vec3::new(0.45, 1.55, 1.12));
    s.light(rocks[0].1 + Vec3::new(-14.0, 6.0, 10.0), 66.0, Vec3::new(1.55, 1.05, 0.42));
    s.light(rorq_pos + Vec3::new(22.0, 6.0, 18.0), 75.0, Vec3::new(1.35, 0.88, 0.38));
    s
}

/// The Glass Spire — Amarr Prime Honor Guard
/// Ceremonial golden procession of Avatar, Aeon, Apocalypses, and Punishers past Amarr Cathedral station.
pub fn the_glass_spire(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-156.0, 42.0, 224.0).lerp(Vec3::new(112.0, 16.0, 198.0), u),
            Vec3::new(-10.0, 6.0, -2.0).lerp(Vec3::new(18.0, 2.0, 12.0), u),
            39.0,
            -0.11 + 0.19 * u,
        ),
        sun: Vec3::new(0.32, 0.34, -0.88),
        sunlight: Vec3::new(10.2, 6.8, 3.2),
        sun_glare: 0.96,
        disc: 0.068,
        spectral_type: "amber",
        ambient: Vec3::new(0.16, 0.17, 0.21),
        bounce: Vec3::new(0.24, 0.21, 0.17),
        fill_axis: Vec3::new(-0.52, -0.26, 0.82),
        sky: "a07",
        sky_tint: Vec3::new(0.92, 0.78, 0.64),
        sky_yaw: 0.52 + 0.02 * u,
        sky_lift: Vec3::new(0.008, 0.005, 0.002),
        stars: 0.64,
        exposure: 1.07,
        bloom: 0.162,
        shadow_center: Vec3::new(4.0, 2.0, 8.0),
        shadow_size: 168.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    // Towering Amarr Cathedral Station (as7) gleaming in golden light
    let spire_pos = Vec3::new(-52.0, 14.0, -48.0);
    s.add("as7", spire_pos, 108.0, Vec3::new(0.03, -0.82, 0.05), 7.2);

    // Ceremonial Golden Procession gliding stately past the cathedral
    let proc_dir = Vec3::new(0.92, 0.08, 0.38).normalize();
    let proc_right = Vec3::Y.cross(proc_dir).normalize();
    let march = proc_dir * (52.0 * u);

    let avatar_pos = Vec3::new(-14.0, -8.0, 24.0) + march;
    let aeon_pos = Vec3::new(-56.0, 22.0, 4.0) + march;
    let apoc1_pos = avatar_pos + proc_dir * 26.0 + proc_right * 28.0 + Vec3::new(0.0, 6.0, 0.0);
    let apoc2_pos = avatar_pos + proc_dir * 18.0 - proc_right * 30.0 + Vec3::new(0.0, -9.0, 0.0);

    add_ship_aimed(&mut s, "avatar", avatar_pos, 64.0, proc_dir, -0.06 + 0.04 * u, 4.8, 0.42);
    add_ship_aimed(&mut s, "aeon", aeon_pos, 34.0, proc_dir, -0.04 + 0.04 * u, 4.4, 0.44);
    add_ship_aimed(&mut s, "apocalypse", apoc1_pos, 18.5, proc_dir, -0.08, 4.5, 0.48);
    add_ship_aimed(&mut s, "apocalypse", apoc2_pos, 18.0, proc_dir, 0.07, 4.5, 0.48);

    // 4x Punisher ceremonial outriders in razor-crisp diamond formation ahead of the Avatar
    let punisher_offsets = [
        proc_dir * 52.0 + Vec3::new(0.0, 3.0, 0.0),
        proc_dir * 42.0 + proc_right * 15.0 + Vec3::new(0.0, 9.0, 0.0),
        proc_dir * 42.0 - proc_right * 15.0 + Vec3::new(0.0, -5.0, 0.0),
        proc_dir * 32.0 + proc_right * 22.0 + Vec3::new(0.0, -10.0, 0.0),
    ];
    for (k, &off) in punisher_offsets.iter().enumerate() {
        let bob = Vec3::new(0.0, 0.8 * (u * TAU + k as f32 * 1.3).sin(), 0.0);
        add_ship_aimed(
            &mut s,
            "punisher",
            avatar_pos + off + bob,
            5.6,
            proc_dir,
            -0.10 + 0.06 * (k % 2) as f32,
            4.6,
            0.58,
        );
    }

    // Subtle ceremonial cathedral patrol & pilgrim traffic
    let mut transit = PortTraffic::new(&mut s, Mat4::IDENTITY, u * 43.0 + 4.0);
    transit.patrol(
        Vec3::new(-225.0, 54.0, -76.0),
        Vec3::new(205.0, 26.0, -68.0),
        Vec3::new(0.0, 14.0, 24.0),
        58.0,
        9.0,
    );
    transit.line(
        Lane::new(
            Vec3::new(-195.0, -28.0, -145.0),
            Vec3::new(-98.0, -14.0, -72.0),
            Vec3::new(42.0, -22.0, -96.0),
            Vec3::new(210.0, 8.0, -165.0),
        ),
        false,
        74.0,
        15.0,
        5,
        false,
        false,
        true,
    );

    // Warm ceremonial solar/cathedral glints & golden rim lights
    let gold_glint = Vec3::new(1.52, 1.10, 0.42);
    s.burst(
        spire_pos + Vec3::new(14.0, 42.0, 12.0),
        14.0 + 2.0 * (u * TAU * 2.0).sin(),
        gold_glint,
        1.15,
        u * 0.8,
        BurstStyle::CynoFlare,
    );
    s.light(spire_pos + Vec3::new(36.0, 24.0, 42.0), 115.0, Vec3::new(1.85, 1.24, 0.46));
    s.light(avatar_pos + Vec3::new(12.0, 18.0, 26.0), 86.0, Vec3::new(1.55, 1.05, 0.42));
    s.light(aeon_pos + Vec3::new(-16.0, 14.0, 22.0), 72.0, Vec3::new(0.42, 0.72, 1.25));
    s
}

/// Iron Fleet — Lonetrek Caldari Navy Review
/// Precision naval parade of Leviathan, Wyvern, Phoenixes, Rokhs, and Merlins over a frozen tundra world.
pub fn iron_fleet(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(150.0, 38.0, 180.0).lerp(Vec3::new(-108.0, 12.0, 168.0), u),
            Vec3::new(6.0, 2.0, 0.0).lerp(Vec3::new(-12.0, 0.0, 8.0), u),
            38.0,
            0.10 - 0.19 * u,
        ),
        sun: Vec3::new(-0.78, 0.36, 0.50),
        sunlight: Vec3::new(5.4, 7.6, 11.0),
        sun_glare: 0.64,
        disc: 0.026,
        spectral_type: "blue",
        ambient: Vec3::new(0.15, 0.23, 0.36),
        bounce: Vec3::new(0.18, 0.32, 0.52),
        fill_axis: Vec3::new(0.74, 0.18, -0.62),
        sky: "c12",
        sky_tint: Vec3::new(0.76, 0.90, 1.18),
        sky_yaw: 0.31 + 0.02 * u,
        stars: 1.42,
        exposure: 1.09,
        bloom: 0.142,
        shadow_center: Vec3::new(0.0, 2.0, 4.0),
        shadow_size: 170.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Frozen tundra world gleaming under steel-blue starlight
    s.planet(
        "tundra",
        Vec3::new(-2420.0, -3520.0, -3240.0),
        2860.0,
        Vec3::new(-0.26, 1.14 + u * 0.052, -0.44),
        Some(Vec3::new(0.06, 0.29, 0.72)),
        Some(Vec3::new(0.58, 0.77, 0.98)),
        0.95,
    );

    // Razor-aligned Caldari Navy Parade Formation cruising along a crisp vector
    let heading = Vec3::new(0.95, 0.02, 0.30).normalize();
    let right = Vec3::Y.cross(heading).normalize();
    let cruise = heading * (48.0 * u);

    let levi_pos = Vec3::new(-28.0, 2.0, -14.0) + cruise;
    let wyvern_pos = levi_pos - heading * 18.0 - right * 46.0 + Vec3::new(0.0, 22.0, 0.0);
    let phoenix1_pos = levi_pos + heading * 24.0 + right * 38.0 + Vec3::new(0.0, -14.0, 0.0);
    let phoenix2_pos = levi_pos + heading * 24.0 - right * 38.0 + Vec3::new(0.0, -10.0, 0.0);

    add_ship_aimed(&mut s, "leviathan", levi_pos, 68.0, heading, 0.02, 5.1, 0.48);
    add_ship_aimed(&mut s, "wyvern", wyvern_pos, 36.0, heading, 0.02, 4.6, 0.50);
    add_ship_aimed(&mut s, "phoenix", phoenix1_pos, 25.0, heading, 0.03, 4.5, 0.52);
    add_ship_aimed(&mut s, "phoenix", phoenix2_pos, 25.0, heading, -0.03, 4.5, 0.52);

    // 3x Rokh battleship vanguard wedge
    let rokh_offsets = [
        heading * 58.0 + Vec3::new(0.0, 6.0, 0.0),
        heading * 46.0 + right * 22.0 + Vec3::new(0.0, 12.0, 0.0),
        heading * 46.0 - right * 22.0 + Vec3::new(0.0, 12.0, 0.0),
    ];
    for &off in &rokh_offsets {
        add_ship_aimed(&mut s, "rokh", levi_pos + off, 16.5, heading, 0.0, 4.3, 0.58);
    }

    // 4x Merlin precision interceptor diamond skimming ahead
    let merlin_offsets = [
        heading * 82.0 + Vec3::new(0.0, -2.0, 0.0),
        heading * 74.0 + right * 11.0 + Vec3::new(0.0, 2.0, 0.0),
        heading * 74.0 - right * 11.0 + Vec3::new(0.0, 2.0, 0.0),
        heading * 66.0 + Vec3::new(0.0, -6.0, 0.0),
    ];
    for &off in &merlin_offsets {
        add_ship_aimed(&mut s, "merlin", levi_pos + off, 5.8, heading, 0.0, 4.2, 0.68);
    }

    // Subtle synchronized Caldari Navy formation strobe beacons & steel-blue hull lighting
    let nav_cyan = Vec3::new(0.32, 0.94, 1.52);
    let nav_pulse = 0.55 + 0.45 * (u * TAU * 3.0).sin().powi(2);
    s.burst(
        levi_pos + heading * 28.0 + Vec3::new(0.0, 10.0, 0.0),
        5.5,
        nav_cyan,
        1.15 * nav_pulse,
        u * 2.0,
        BurstStyle::MuzzleFlash,
    );
    s.burst(
        wyvern_pos + heading * 14.0 + Vec3::new(0.0, 6.0, 0.0),
        4.2,
        nav_cyan,
        1.05 * nav_pulse,
        u * 2.0 + 0.25,
        BurstStyle::MuzzleFlash,
    );

    s.light(levi_pos + Vec3::new(26.0, 22.0, 32.0), 96.0, Vec3::new(0.34, 1.28, 2.45));
    s.light(wyvern_pos + Vec3::new(16.0, 12.0, 24.0), 76.0, Vec3::new(0.30, 1.15, 2.20));
    s.light(phoenix1_pos + Vec3::new(12.0, -6.0, 18.0), 68.0, Vec3::new(1.25, 0.68, 0.28));
    s
}

/// Vertical Rust — Heimatar Minmatar Drydock
/// Vertical Naglfar dreadnought & Hel over a glowing cinder world
/// with Hurricane/Rupture patrol and 3x welder drones stitching repair arcs across its hull.
pub fn vertical_rust(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(124.0, -34.0, 148.0).lerp(Vec3::new(-42.0, 26.0, 168.0), u),
            Vec3::new(0.0, 6.0, 0.0).lerp(Vec3::new(-4.0, 14.0, -2.0), u),
            41.0,
            -0.14 + 0.22 * u,
        ),
        sun: Vec3::new(-0.74, 0.26, -0.58),
        sunlight: Vec3::new(9.2, 5.1, 2.3),
        sun_glare: 0.72,
        disc: 0.042,
        spectral_type: "amber",
        ambient: Vec3::new(0.18, 0.14, 0.16),
        bounce: Vec3::new(0.46, 0.17, 0.08),
        fill_axis: Vec3::new(0.25, -0.82, 0.45),
        sky: "m09",
        sky_tint: Vec3::new(1.06, 0.78, 0.68),
        sky_yaw: 0.34,
        stars: 1.15,
        exposure: 1.07,
        bloom: 0.152,
        shadow_center: Vec3::new(0.0, 6.0, 0.0),
        shadow_size: 115.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    s.planet(
        "cinder",
        Vec3::new(-1850.0, -3720.0, -3980.0),
        2860.0,
        Vec3::new(0.14, -0.35 + u * 0.072, 0.42),
        Some(Vec3::new(0.68, 0.20, 0.06)),
        Some(Vec3::new(1.04, 0.70, 0.56)),
        1.04,
    );

    let nag_pos = Vec3::new(2.0, 4.0, 0.0);
    let nag_rot = Vec3::new(0.04, -0.62, -0.06);
    let nag_world = Mat4::from_translation(nag_pos) * euler_yxz(nag_rot) * Mat4::from_scale(Vec3::splat(74.0));
    s.add("naglfar", nag_pos, 74.0, nag_rot, 4.8);
    s.add("hel", Vec3::new(-148.0 + 18.0 * u, 42.0, -215.0), 62.0, Vec3::new(0.05, 1.18, -0.14), 3.4);
    add_ship_rot(
        &mut s,
        "hurricane",
        Vec3::new(-78.0 + 96.0 * u, -24.0 + 6.0 * u, 64.0),
        16.0,
        Vec3::new(-0.04, 1.38, -0.19),
        4.1,
        0.62,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "rupture",
        Vec3::new(-102.0 + 104.0 * u, -14.0 + 8.0 * u, 42.0),
        11.5,
        Vec3::new(-0.03, 1.36, -0.15),
        3.8,
        0.65,
        Vec3::ZERO,
    );

    for k in 0..3 {
        let kf = k as f32;
        let f = u - kf * 0.05;
        let sweep = smoothstep(0.08, 0.92, f);
        let dir_sign = if k == 1 { -1.0 } else { 1.0 };
        let y_local = -0.30 + kf * 0.28 + dir_sign * (sweep - 0.5) * 0.18;
        let z_local = 0.06 + (kf - 1.0) * 0.09 + 0.03 * (TAU * (f * 1.8 + kf * 0.37)).sin();
        let contact = nag_world.transform_point3(Vec3::new(0.16, y_local, z_local));

        let drone_offset = Vec3::new(
            18.5 + kf * 2.4 + 1.4 * (TAU * (f * 1.3 + kf * 0.41)).sin(),
            -16.0 + kf * 19.0 + dir_sign * (sweep - 0.5) * 14.0 + 1.8 * (5.5 * f + kf * 1.7).cos(),
            16.0 + (kf - 1.0) * 8.0 + 1.5 * (TAU * (f + kf * 0.23)).cos(),
        );
        let drone = nag_pos + drone_offset;
        let forward = (contact - drone).normalize_or_zero();
        let heading = euler_yxz(Vec3::new(
            -forward.y.clamp(-1.0, 1.0).asin(),
            forward.x.atan2(forward.z),
            0.16 * (6.0 * f + kf * 2.8).sin(),
        ));
        let drone_size = 2.6;
        s.actors.push(Actor {
            mesh: "welder",
            skin: None,
            world: Mat4::from_translation(drone) * heading * Mat4::from_scale(Vec3::splat(drone_size)),
            glow: 3.1,
            colour: Vec3::ONE,
            casts: true,
            surface: None,
            throttle: 0.24 + 0.14 * (TAU * f + kf).sin().abs(),
            bend: Vec3::ZERO,
        });

        let active = smoothstep(0.03, 0.11, f) * (1.0 - smoothstep(0.86, 0.95, f));
        let power = active * (0.82 + 0.18 * (TAU * (12.0 * f + kf * 0.37)).sin());
        let mut beam = Beam::repair(drone + forward * (drone_size * 0.56), contact, power, kf * 0.33);
        beam.width = 0.32;
        s.beams.push(beam);
        s.light(contact - forward * 1.2, 22.0, Vec3::new(0.42, 4.6, 7.2) * power);
    }

    s.light(Vec3::new(-28.0, -22.0, 26.0), 68.0, Vec3::new(3.2, 1.05, 0.26));
    s.light(Vec3::new(32.0, 24.0, 22.0), 58.0, Vec3::new(0.32, 0.92, 1.85));
    s
}

/// Emerald Tide — Essence Gallente Sovereign
/// Organic green Erebus Titan, Nyx, Thanatos & 2x Dominix
/// gliding over a lush emerald Terra world with glowing night-side city ports under g05 nebula.
pub fn emerald_tide(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(146.0, 58.0, 142.0).lerp(Vec3::new(-28.0, 32.0, 188.0), u),
            Vec3::new(4.0, -4.0, -4.0).lerp(Vec3::new(-8.0, -2.0, 2.0), u),
            39.0,
            -0.15 + 0.22 * u,
        ),
        sun: Vec3::new(0.66, 0.34, 0.54),
        sunlight: Vec3::new(5.8, 7.2, 6.4),
        sun_glare: 0.56,
        disc: 0.028,
        spectral_type: "white",
        ambient: Vec3::new(0.11, 0.25, 0.24),
        bounce: Vec3::new(0.08, 0.32, 0.26),
        fill_axis: Vec3::new(-0.45, -0.78, 0.38),
        sky: "g05",
        sky_tint: Vec3::new(0.62, 0.92, 0.84),
        sky_yaw: 0.42,
        stars: 0.92,
        exposure: 1.06,
        bloom: 0.145,
        shadow_center: Vec3::new(0.0, 2.0, 0.0),
        shadow_size: 125.0,
        seconds: u * 44.0,
        ..Default::default()
    };

    s.planet(
        "terra",
        Vec3::new(-2920.0, -3460.0, -2740.0),
        2780.0,
        Vec3::new(0.16, 2.48 + 0.062 * u, -0.38),
        Some(Vec3::new(0.06, 0.44, 0.36)),
        Some(Vec3::new(0.62, 1.08, 0.86)),
        0.72,
    );

    add_ship_rot(
        &mut s,
        "erebus",
        Vec3::new(14.0 - 18.0 * u, 4.0, 0.0),
        78.0,
        Vec3::new(0.03, -1.18, -0.07),
        4.5,
        0.44,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "nyx",
        Vec3::new(72.0 - 24.0 * u, 26.0, -86.0),
        46.0,
        Vec3::new(0.02, -1.20, -0.09),
        3.9,
        0.48,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "thanatos",
        Vec3::new(-64.0 - 28.0 * u, -24.0, -74.0),
        36.0,
        Vec3::new(0.04, -1.16, -0.11),
        3.7,
        0.50,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "dominix",
        Vec3::new(-38.0 - 36.0 * u, -10.0, 48.0),
        17.5,
        Vec3::new(0.02, -1.15, -0.14),
        4.0,
        0.56,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "dominix",
        Vec3::new(42.0 - 34.0 * u, 18.0, 38.0),
        16.0,
        Vec3::new(0.01, -1.19, -0.06),
        3.8,
        0.54,
        Vec3::ZERO,
    );

    s.light(Vec3::new(-22.0, -14.0, 26.0), 64.0, Vec3::new(0.18, 1.45, 1.18));
    s.light(Vec3::new(36.0, 22.0, 18.0), 54.0, Vec3::new(0.45, 1.12, 1.55));
    s
}

/// Skyward Shield — Genesis Upwell Bastion
/// Wyvern, Rokh & Scorpion patrolling an Astrahus and distant
/// Fortizar over a bright blue star under c16 cobalt nebula with subtle cyan shield hum flares.
pub fn skyward_shield(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-118.0, -34.0, 168.0).lerp(Vec3::new(72.0, 26.0, 178.0), u),
            Vec3::new(-4.0, 6.0, -8.0).lerp(Vec3::new(8.0, 10.0, -6.0), u),
            42.0,
            -0.11 + 0.20 * u,
        ),
        sun: Vec3::new(0.26, -0.18, -0.95),
        sunlight: Vec3::new(5.6, 8.8, 14.8),
        sun_glare: 0.78,
        disc: 0.138,
        spectral_type: "blue",
        ambient: Vec3::new(0.11, 0.19, 0.34),
        bounce: Vec3::new(0.14, 0.32, 0.56),
        fill_axis: Vec3::new(-0.32, 0.62, 0.72),
        sky: "c16",
        sky_tint: Vec3::new(0.76, 0.94, 1.24),
        sky_yaw: 0.24,
        stars: 1.12,
        exposure: 1.04,
        bloom: 0.155,
        shadow_center: Vec3::new(0.0, 6.0, 0.0),
        shadow_size: 130.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    s.add("astrahus", Vec3::new(-6.0, 4.0, -10.0), 74.0, Vec3::new(0.04, 0.54, -0.05), 4.5);
    s.add_ex(
        "fortizar",
        Vec3::new(-165.0, 56.0, -245.0),
        Vec3::splat(78.0),
        Vec3::new(0.02, -0.82, 0.04),
        3.6,
        Vec3::new(0.92, 0.96, 1.04),
        false,
    );

    let wyvern_pos = Vec3::new(86.0 - 44.0 * u, 34.0 - 4.0 * u, 28.0 + 14.0 * u);
    add_ship_rot(&mut s, "wyvern", wyvern_pos, 46.0, Vec3::new(-0.02, -1.26, 0.09), 4.2, 0.46, Vec3::ZERO);
    add_ship_rot(
        &mut s,
        "rokh",
        Vec3::new(-68.0 + 62.0 * u, -16.0 + 4.0 * u, 54.0 - 8.0 * u),
        19.0,
        Vec3::new(0.03, 1.44, -0.14),
        4.4,
        0.58,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "scorpion",
        Vec3::new(24.0 - 36.0 * u, -24.0 + 6.0 * u, 62.0 - 12.0 * u),
        17.5,
        Vec3::new(-0.04, -1.32, 0.16),
        4.0,
        0.55,
        Vec3::ZERO,
    );

    let hum_a = 0.46 + 0.18 * (u * TAU * 3.0).sin();
    let hum_b = 0.42 + 0.16 * (u * TAU * 3.0 + 2.1).sin();
    let hum_c = 0.38 + 0.16 * (u * TAU * 2.5 + 4.2).sin();
    s.burst_with_light(
        Vec3::new(-6.0, 26.0, 4.0),
        14.5,
        Vec3::new(0.24, 0.86, 1.25),
        hum_a,
        (u * 2.6).fract(),
        BurstStyle::ShieldHit,
        58.0,
        1.1,
    );
    s.burst_with_light(
        Vec3::new(-14.0, -14.0, 12.0),
        11.5,
        Vec3::new(0.20, 0.78, 1.20),
        hum_b,
        (u * 2.6 + 0.42).fract(),
        BurstStyle::ShieldHit,
        48.0,
        1.0,
    );
    s.burst(
        wyvern_pos + Vec3::new(-12.0, 2.0, 6.0),
        9.0,
        Vec3::new(0.30, 0.88, 1.22),
        hum_c,
        (u * 2.2 + 0.73).fract(),
        BurstStyle::ShieldHit,
    );

    s.light(Vec3::new(14.0, 14.0, 28.0), 66.0, Vec3::new(0.24, 0.82, 1.52));
    s.light(Vec3::new(-32.0, -4.0, 32.0), 56.0, Vec3::new(0.32, 0.64, 1.28));
    s
}

/// Pochven Pilgrimage — Krai Perun Triglavian Conduit
/// Monumental Zirnitra dreadnought, Vigil (Leshak), Drekavac,
/// Kikimora & gate_trig silhouetted across a gigantic boiling crimson ember sun in m12 Pochven space.
pub fn pochven_pilgrimage(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-78.0, -18.0, 178.0).lerp(Vec3::new(66.0, 16.0, 172.0), u),
            Vec3::new(4.0, 4.0, -8.0).lerp(Vec3::new(-6.0, 2.0, -6.0), u),
            40.0,
            -0.12 + 0.22 * u,
        ),
        sun: Vec3::new(0.06, 0.03, -1.0),
        sunlight: Vec3::new(13.8, 2.25, 0.68),
        sun_glare: 0.92,
        disc: 0.21,
        spectral_type: "ember",
        ambient: Vec3::new(0.14, 0.08, 0.11),
        bounce: Vec3::new(0.24, 0.10, 0.14),
        fill_axis: Vec3::new(-0.34, 0.42, 0.86),
        sky: "m12",
        sky_tint: Vec3::new(1.02, 0.36, 0.28),
        sky_yaw: 0.41,
        stars: 0.76,
        sky_lift: Vec3::new(0.011, 0.002, 0.002),
        exposure: 1.04,
        bloom: 0.184,
        shadow_center: Vec3::ZERO,
        shadow_size: 135.0,
        seconds: u * 44.0,
        ..Default::default()
    };

    s.add("gate_trig", Vec3::new(56.0, 14.0, -108.0), 72.0, Vec3::new(0.06, -0.34, 0.14), 6.2);
    add_ship_rot(
        &mut s,
        "zirnitra",
        Vec3::new(-8.0 + 16.0 * u, 2.0, 0.0),
        70.0,
        Vec3::new(0.06, -1.16, 0.18),
        6.4,
        0.46,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "vigil",
        Vec3::new(-72.0 + 26.0 * u, 24.0, -48.0),
        34.0,
        Vec3::new(0.09, -1.20, 0.28),
        5.8,
        0.54,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "drekavac",
        Vec3::new(48.0 - 32.0 * u, -20.0 + 4.0 * u, 38.0),
        20.0,
        Vec3::new(-0.04, -1.24, 0.22),
        5.6,
        0.62,
        Vec3::ZERO,
    );
    add_ship_rot(
        &mut s,
        "kikimora",
        Vec3::new(22.0 - 44.0 * u, -10.0 + 8.0 * u, 64.0),
        11.5,
        Vec3::new(0.05, -1.28, 0.34),
        5.9,
        0.74,
        Vec3::ZERO,
    );

    s.light(Vec3::new(4.0, -4.0, 18.0), 58.0, Vec3::new(6.8, 0.38, 0.10));
    s.light(Vec3::new(-24.0, 26.0, 32.0), 62.0, Vec3::new(0.55, 0.92, 1.65));
    s
}
