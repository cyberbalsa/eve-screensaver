use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::traffic::{traffic_at_jita, traffic_at_yard};
use crate::scenes::{Actor, Beam, BeamStyle, BurstStyle, Scene, Viewpoint, euler_yxz};

fn smoothstep(start: f32, end: f32, t: f32) -> f32 {
    let f = ((t - start) / (end - start)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

#[allow(clippy::too_many_arguments)]
fn add_ship(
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
        world,
        glow,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle,
        bend,
    });
}

/// 44: Heimatar Minmatar Drydock — vertical Naglfar dreadnought & Hel over a glowing cinder world
/// with Hurricane/Rupture patrol and 3× welder drones stitching repair arcs across its hull.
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
    add_ship(
        &mut s,
        "hurricane",
        Vec3::new(-78.0 + 96.0 * u, -24.0 + 6.0 * u, 64.0),
        16.0,
        Vec3::new(-0.04, 1.38, -0.19),
        4.1,
        0.62,
        Vec3::ZERO,
    );
    add_ship(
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

/// 45: Essence Gallente Sovereign — organic green Erebus Titan, Nyx, Thanatos & 2× Dominix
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

    add_ship(
        &mut s,
        "erebus",
        Vec3::new(14.0 - 18.0 * u, 4.0, 0.0),
        78.0,
        Vec3::new(0.03, -1.18, -0.07),
        4.5,
        0.44,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "nyx",
        Vec3::new(72.0 - 24.0 * u, 26.0, -86.0),
        46.0,
        Vec3::new(0.02, -1.20, -0.09),
        3.9,
        0.48,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "thanatos",
        Vec3::new(-64.0 - 28.0 * u, -24.0, -74.0),
        36.0,
        Vec3::new(0.04, -1.16, -0.11),
        3.7,
        0.50,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "dominix",
        Vec3::new(-38.0 - 36.0 * u, -10.0, 48.0),
        17.5,
        Vec3::new(0.02, -1.15, -0.14),
        4.0,
        0.56,
        Vec3::ZERO,
    );
    add_ship(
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

/// 46: Placid Gas Giant Horizon — Sisters of EVE Nestor, Stratios & 2× Astero banking dynamically
/// above the sunlit cloud bands of a colossal gas giant under pearlescent g08 sky & warm amber rim sun.
pub fn ring_skimmer(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-118.0, 34.0, 118.0).lerp(Vec3::new(62.0, 12.0, 138.0), u),
            Vec3::new(4.0, -2.0, 0.0).lerp(Vec3::new(-6.0, 4.0, -4.0), u),
            42.0,
            0.18 - 0.34 * u,
        ),
        sun: Vec3::new(-0.78, 0.16, -0.60),
        sunlight: Vec3::new(9.4, 6.8, 3.9),
        sun_glare: 0.78,
        disc: 0.048,
        spectral_type: "amber",
        ambient: Vec3::new(0.18, 0.20, 0.26),
        bounce: Vec3::new(0.42, 0.30, 0.22),
        fill_axis: Vec3::new(0.28, -0.88, 0.34),
        sky: "g08",
        sky_tint: Vec3::new(0.96, 0.94, 0.98),
        sky_yaw: 0.28,
        stars: 0.88,
        exposure: 1.07,
        bloom: 0.148,
        shadow_center: Vec3::new(0.0, 0.0, 0.0),
        shadow_size: 110.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    s.planet(
        "gas",
        Vec3::new(640.0, -3420.0, -2180.0),
        3240.0,
        Vec3::new(0.08, 0.62 + 0.082 * u, 0.19),
        Some(Vec3::new(0.58, 0.36, 0.18)),
        Some(Vec3::new(1.02, 0.84, 0.68)),
        1.04,
    );

    let lift = 4.0 * (u * PI).sin();
    add_ship(
        &mut s,
        "nestor",
        Vec3::new(-18.0 + 36.0 * u, 2.0 + lift, 0.0),
        56.0,
        Vec3::new(0.04, 1.12, -0.31 + 0.10 * u),
        4.2,
        0.68,
        Vec3::new(0.0, 0.14, 0.0),
    );
    add_ship(
        &mut s,
        "stratios",
        Vec3::new(16.0 + 44.0 * u, -12.0 + 5.0 * u, 38.0 - 8.0 * u),
        24.0,
        Vec3::new(0.06, 1.18, -0.38 + 0.12 * u),
        3.9,
        0.74,
        Vec3::new(0.0, 0.18, 0.0),
    );
    add_ship(
        &mut s,
        "astero",
        Vec3::new(-38.0 + 54.0 * u, 16.0 - 4.0 * u, 26.0 + 6.0 * u),
        8.6,
        Vec3::new(-0.03, 1.08, -0.44 + 0.16 * u),
        3.7,
        0.82,
        Vec3::new(0.0, 0.22, 0.0),
    );
    add_ship(
        &mut s,
        "astero",
        Vec3::new(-52.0 + 50.0 * u, -16.0 + 6.0 * u, -34.0 + 10.0 * u),
        7.8,
        Vec3::new(0.05, 1.15, -0.36 + 0.14 * u),
        3.6,
        0.80,
        Vec3::new(0.0, 0.20, 0.0),
    );

    s.light(Vec3::new(-24.0, -10.0, 24.0), 58.0, Vec3::new(1.85, 1.08, 0.48));
    s.light(Vec3::new(26.0, 22.0, 18.0), 52.0, Vec3::new(0.68, 0.84, 1.25));
    s
}

/// 47: Thera Wormhole Anomaly — Stratios & Astero drifting cautiously before a pulsing cyan-violet
/// wormhole singularity framed by an ancient gate_trig monolith in stark j02 deep space.
pub fn thera_rift(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-94.0, 24.0, 148.0).lerp(Vec3::new(44.0, -8.0, 156.0), u),
            Vec3::new(0.0, 2.0, -28.0).lerp(Vec3::new(-4.0, 0.0, -34.0), u),
            40.0,
            -0.09 + 0.17 * u,
        ),
        sun: Vec3::new(0.72, 0.42, 0.44),
        sunlight: Vec3::new(2.2, 2.8, 4.1),
        sun_glare: 0.34,
        disc: 0.011,
        spectral_type: "blue",
        ambient: Vec3::new(0.08, 0.12, 0.22),
        bounce: Vec3::new(0.14, 0.22, 0.38),
        fill_axis: Vec3::new(-0.35, 0.12, -0.92),
        sky: "j02",
        sky_tint: Vec3::new(0.76, 0.84, 1.12),
        sky_yaw: 0.52,
        stars: 1.85,
        exposure: 1.06,
        bloom: 0.172,
        shadow_center: Vec3::new(0.0, 0.0, 0.0),
        shadow_size: 120.0,
        seconds: u * 44.0,
        ..Default::default()
    };

    let rift = Vec3::new(4.0, 2.0, -64.0);
    s.add("gate_trig", Vec3::new(4.0, 0.0, -64.0), 62.0, Vec3::new(0.08, 0.22 + 0.05 * u, -0.12), 4.4);
    add_ship(
        &mut s,
        "stratios",
        Vec3::new(-32.0 + 12.0 * u, -8.0 + 2.5 * (u * PI).sin(), 42.0 - 10.0 * u),
        32.0,
        Vec3::new(0.04, 2.74, -0.14 + 0.06 * u),
        3.6,
        0.26,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "astero",
        Vec3::new(26.0 - 8.0 * u, 12.0 - 3.0 * u, 28.0 - 12.0 * u),
        9.5,
        Vec3::new(-0.05, -2.68, 0.16 - 0.08 * u),
        3.8,
        0.30,
        Vec3::ZERO,
    );

    let pulse = 0.86 + 0.14 * (u * TAU * 2.0).sin();
    s.burst_with_light(
        rift,
        34.0 * (0.94 + 0.06 * pulse),
        Vec3::new(0.46, 0.26, 1.05),
        1.35 * pulse,
        u * 0.65,
        BurstStyle::CynoFlare,
        145.0,
        1.6,
    );
    s.burst_with_light(
        rift + Vec3::new(0.0, 0.0, 2.0),
        17.5 * (0.96 + 0.04 * pulse),
        Vec3::new(0.28, 0.92, 1.18),
        1.75 * pulse,
        u * 0.65 + 0.35,
        BurstStyle::CynoFlare,
        95.0,
        1.4,
    );
    s.burst(
        rift + Vec3::new(0.0, 0.0, 1.0),
        25.0,
        Vec3::new(0.35, 0.65, 1.15),
        0.72 * pulse,
        (u * 1.4).fract(),
        BurstStyle::ShieldHit,
    );

    s.beam(
        rift + Vec3::new(0.0, -118.0, 0.0),
        rift + Vec3::new(0.0, 118.0, 0.0),
        Vec3::new(0.32, 0.74, 1.15),
        0.88 * pulse,
        5.2,
        0.26,
        0.15,
        BeamStyle::WarpPillar,
    );
    s.beam(
        rift + Vec3::new(-22.0, -82.0, 6.0),
        rift + Vec3::new(22.0, 82.0, -6.0),
        Vec3::new(0.58, 0.28, 1.12),
        0.52 * pulse,
        2.8,
        0.19,
        0.62,
        BeamStyle::WarpPillar,
    );

    s.light(Vec3::new(-18.0, -2.0, 18.0), 58.0, Vec3::new(0.32, 1.38, 2.25) * pulse);
    s.light(Vec3::new(20.0, 10.0, 8.0), 52.0, Vec3::new(0.95, 0.45, 2.10) * pulse);
    s
}

/// 48: Jita IV Nocturnal Approach — near-eclipse flyby of Jita 4-4 silhouetted against a dark
/// crescent Selene moon so holographic billboards, cyan-gold bay lights & traffic wakes glow vividly.
pub fn night_market(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(138.0, 32.0, 134.0).lerp(Vec3::new(26.0, 18.0, 174.0), u),
            Vec3::new(-4.0, 18.0, 12.0).lerp(Vec3::new(6.0, 15.0, 8.0), u),
            44.0,
            0.09 - 0.17 * u,
        ),
        sun: Vec3::new(-0.34, 0.11, -0.93),
        sunlight: Vec3::new(2.9, 3.1, 3.8),
        sun_glare: 0.58,
        disc: 0.019,
        spectral_type: "white",
        ambient: Vec3::new(0.08, 0.13, 0.22),
        bounce: Vec3::new(0.11, 0.18, 0.30),
        fill_axis: Vec3::new(0.45, -0.25, 0.85),
        sky: "c02",
        sky_tint: Vec3::new(0.54, 0.62, 0.78),
        sky_yaw: 0.31,
        stars: 1.18,
        sky_lift: Vec3::new(0.003, 0.005, 0.009),
        exposure: 1.04,
        bloom: 0.175,
        mist: Vec3::new(0.012, 0.020, 0.034),
        density: 0.00052,
        shadow_center: Vec3::new(0.0, 12.0, 0.0),
        shadow_size: 112.0,
        seconds: u * 43.0,
        ..Default::default()
    };

    s.planet(
        "selene",
        Vec3::new(-540.0, 190.0, -3460.0),
        1740.0,
        Vec3::new(0.08, -0.44 + u * 0.018, -0.22),
        None,
        Some(Vec3::new(0.76, 0.84, 0.96)),
        0.95,
    );
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 5.4);
    traffic_at_jita(&mut s, u * 43.0 + 22.0);

    s.light(Vec3::new(10.0, 15.0, 38.0), 46.0, Vec3::new(0.24, 0.96, 1.65));
    s.light(Vec3::new(34.0, 32.0, 16.0), 44.0, Vec3::new(1.55, 0.92, 0.28));
    s.light(Vec3::new(-12.0, 48.0, 18.0), 42.0, Vec3::new(0.22, 0.98, 1.48));
    s.light(Vec3::new(-28.0, 12.0, 24.0), 38.0, Vec3::new(1.38, 0.78, 0.24));
    s
}

/// 49: Genesis Upwell Bastion — Wyvern, Rokh & Scorpion patrolling an Astrahus and distant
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
    add_ship(&mut s, "wyvern", wyvern_pos, 46.0, Vec3::new(-0.02, -1.26, 0.09), 4.2, 0.46, Vec3::ZERO);
    add_ship(
        &mut s,
        "rokh",
        Vec3::new(-68.0 + 62.0 * u, -16.0 + 4.0 * u, 54.0 - 8.0 * u),
        19.0,
        Vec3::new(0.03, 1.44, -0.14),
        4.4,
        0.58,
        Vec3::ZERO,
    );
    add_ship(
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

/// 50: Pure Blind Mordu's Legion — razor-flat Barghest flanked by 2× Orthrus & 2× Garmur
/// slicing diagonally across a stark j01 starfield with crisp white-blue thruster wakes.
pub fn legion_patrol(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(112.0, 56.0, 134.0).lerp(Vec3::new(-54.0, 22.0, 146.0), u),
            Vec3::new(-4.0, 2.0, 2.0).lerp(Vec3::new(10.0, -2.0, -4.0), u),
            36.0,
            0.16 - 0.28 * u,
        ),
        sun: Vec3::new(-0.68, 0.44, -0.58),
        sunlight: Vec3::new(7.4, 8.2, 9.8),
        sun_glare: 0.52,
        disc: 0.018,
        spectral_type: "white",
        ambient: Vec3::new(0.11, 0.15, 0.24),
        bounce: Vec3::new(0.16, 0.24, 0.40),
        fill_axis: Vec3::new(0.74, -0.34, 0.56),
        sky: "j01",
        sky_tint: Vec3::new(0.88, 0.96, 1.14),
        sky_yaw: 0.14,
        stars: 1.85,
        exposure: 1.07,
        bloom: 0.162,
        shadow_center: Vec3::ZERO,
        shadow_size: 115.0,
        seconds: u * 41.0,
        ..Default::default()
    };

    let dir = Vec3::new(0.84, 0.22, 0.49).normalize();
    add_ship(
        &mut s,
        "barghest",
        dir * (-10.0 + 24.0 * u),
        62.0,
        Vec3::new(-0.18, 1.04, -0.26),
        4.8,
        0.84,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "orthrus",
        Vec3::new(-46.0, 16.0, -22.0) + dir * (-16.0 + 36.0 * u),
        27.0,
        Vec3::new(-0.19, 1.05, -0.31),
        4.5,
        0.88,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "orthrus",
        Vec3::new(26.0, -18.0, -44.0) + dir * (-14.0 + 34.0 * u),
        26.0,
        Vec3::new(-0.17, 1.03, -0.22),
        4.4,
        0.86,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "garmur",
        Vec3::new(42.0, 10.0, 32.0) + dir * (-20.0 + 48.0 * u),
        11.5,
        Vec3::new(-0.20, 1.06, -0.35),
        4.3,
        0.94,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "garmur",
        Vec3::new(-18.0, -14.0, 44.0) + dir * (-22.0 + 52.0 * u),
        11.0,
        Vec3::new(-0.16, 1.02, -0.28),
        4.2,
        0.92,
        Vec3::ZERO,
    );

    s.light(Vec3::new(-32.0, -10.0, -18.0), 62.0, Vec3::new(0.65, 1.25, 2.40));
    s.light(Vec3::new(24.0, 26.0, 22.0), 56.0, Vec3::new(1.10, 1.35, 1.85));
    s
}

/// 51: Sinq Laison Capital Repair — intimate shipyard diorama of a Moros dreadnought moored
/// beside port9 with yard traffic in the misty background while 4× welder drones & Tender repair its bow.
pub fn drydock_overhaul(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(0.56, 0.68, -0.47),
        sunlight: Vec3::new(4.3, 4.1, 3.8),
        sun_glare: 0.58,
        disc: 0.022,
        spectral_type: "white",
        ambient: Vec3::new(0.16, 0.24, 0.32),
        bounce: Vec3::new(0.18, 0.30, 0.38),
        fill_axis: Vec3::new(-0.64, -0.22, 0.78),
        sky: "g10",
        sky_yaw: 0.38,
        stars: 0.96,
        sky_tint: Vec3::new(0.76, 0.84, 0.92),
        exposure: 1.09,
        bloom: 0.148,
        mist: Vec3::new(0.036, 0.052, 0.068),
        density: 0.0024,
        shadow_center: Vec3::new(28.0, 5.0, 66.0),
        shadow_size: 32.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    s.add("port9", Vec3::ZERO, 93.0, Vec3::ZERO, 2.35);
    s.light(Vec3::new(11.0, 5.0, 22.0), 34.0, Vec3::new(0.32, 1.85, 3.15));
    traffic_at_yard(&mut s, 14.0 + u * 39.0);

    let berth = Mat4::from_translation(Vec3::new(28.0, 5.0, 66.0)) * Mat4::from_rotation_y(-1.18);
    let hull_size = 5.4;
    let breath = 0.06 * (u * TAU).sin();
    let hold = berth
        * Mat4::from_translation(Vec3::new(0.0, breath, 0.0))
        * Mat4::from_scale(Vec3::splat(hull_size));
    s.actors.push(Actor {
        mesh: "moros",
        world: hold,
        glow: 2.8,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.06,
        bend: Vec3::ZERO,
    });

    for k in 0..4 {
        let kf = k as f32;
        let f = u - kf * 0.048;
        let approach = 1.0 - smoothstep(0.02, 0.18, f);
        let retract = smoothstep(0.72, 0.94, f);
        let sweep = smoothstep(0.14, 0.74, f);
        let dir = if k % 2 == 0 { sweep } else { 1.0 - sweep };

        let target_y = 0.44 - kf * 0.29;
        let contact = hold.transform_point3(Vec3::new(
            0.34,
            target_y + 0.022 * (46.0 * f + 1.9 * kf).sin(),
            0.08 + 0.44 * dir,
        ));
        let p = Vec3::new(
            1.16 + 0.12 * (kf - 1.5).abs() + 0.32 * approach + 0.56 * retract
                + 0.038 * (TAU * (f * 1.35 + 0.27 * kf)).sin(),
            target_y + 0.06 * (kf - 1.5) + 0.11 * (5.5 * f + kf * 1.8).sin()
                + (1.5 - kf) * (0.22 * approach + 0.28 * retract),
            -0.06 + 0.54 * dir - 0.92 * approach - 1.24 * retract + 0.055 * (f * TAU).cos(),
        );
        let drone = berth.transform_point3(p * hull_size);
        let forward = (contact - drone).normalize_or_zero();
        let heading = euler_yxz(Vec3::new(
            -forward.y.clamp(-1.0, 1.0).asin(),
            forward.x.atan2(forward.z),
            0.17 * (6.5 * f + kf * 3.1).sin(),
        ));
        let drone_size = 0.48;
        s.actors.push(Actor {
            mesh: "welder",
            world: Mat4::from_translation(drone) * heading * Mat4::from_scale(Vec3::splat(drone_size)),
            glow: 2.4,
            colour: Vec3::ONE,
            casts: true,
            surface: None,
            throttle: 0.14 + 0.22 * (approach + retract),
            bend: Vec3::ZERO,
        });

        let active = smoothstep(0.13, 0.17, f) * (1.0 - smoothstep(0.71, 0.76, f));
        let power = active * (0.84 + 0.16 * (TAU * (13.0 * f + kf * 0.29)).sin());
        s.beams.push(Beam::repair(
            drone + forward * (drone_size * 0.56),
            contact,
            power,
            kf * 0.24,
        ));
        s.light(contact - forward * 0.24, 2.2, Vec3::new(0.40, 5.8, 8.2) * power);
    }

    let tender_pos = Vec3::new(
        5.2 + 0.45 * (3.8 * u).sin(),
        2.9 + 0.22 * (7.2 * u).cos(),
        -4.6 + 1.15 * (2.9 * u).sin(),
    );
    let tender = berth
        * Mat4::from_translation(tender_pos)
        * Mat4::from_rotation_y(-0.56)
        * Mat4::from_scale(Vec3::splat(0.72));
    s.actors.push(Actor {
        mesh: "tender",
        world: tender,
        glow: 2.7,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.19,
        bend: Vec3::ZERO,
    });
    s.light(berth.transform_point3(tender_pos + Vec3::new(-1.2, -0.4, 1.4)), 9.5, Vec3::new(1.45, 0.92, 0.34));

    let angle = 0.62 + 0.94 * u;
    let radius = 21.2 - 3.4 * (u * PI).sin();
    let eye = berth.transform_point3(Vec3::new(
        angle.sin() * radius,
        3.8 - 4.2 * u,
        angle.cos() * radius + 1.4,
    ));
    let focus = berth.transform_point3(Vec3::new(0.6, 0.15, 1.2));
    s.camera = Viewpoint::new(eye, focus, 38.0, 0.075 - 0.145 * u);
    s
}

/// 52: Aridia Deep-Space Hauler — gilded Amarr Providence jump freighter escorted by 2× Harbinger,
/// 2× Omen & 3× Punisher ghosting silently past an ember red dwarf under warm a10 golden-amber nebula.
pub fn silent_convoy(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(132.0, 34.0, 142.0).lerp(Vec3::new(-38.0, 14.0, 174.0), u),
            Vec3::new(-6.0, 2.0, 0.0).lerp(Vec3::new(8.0, 0.0, 2.0), u),
            38.0,
            -0.10 + 0.18 * u,
        ),
        sun: Vec3::new(-0.32, 0.14, -0.94),
        sunlight: Vec3::new(10.2, 4.4, 1.7),
        sun_glare: 0.82,
        disc: 0.135,
        spectral_type: "ember",
        ambient: Vec3::new(0.16, 0.13, 0.17),
        bounce: Vec3::new(0.28, 0.18, 0.11),
        fill_axis: Vec3::new(0.62, -0.24, 0.74),
        sky: "a10",
        sky_tint: Vec3::new(1.06, 0.84, 0.62),
        sky_yaw: 0.56,
        stars: 1.08,
        exposure: 1.07,
        bloom: 0.158,
        shadow_center: Vec3::ZERO,
        shadow_size: 120.0,
        seconds: u * 45.0,
        ..Default::default()
    };

    add_ship(
        &mut s,
        "providence",
        Vec3::new(-16.0 + 28.0 * u, 0.0, 0.0),
        74.0,
        Vec3::new(0.02, 1.32, -0.05),
        4.8,
        0.34,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "harbinger",
        Vec3::new(-52.0 + 36.0 * u, 24.0, -34.0),
        20.0,
        Vec3::new(0.01, 1.34, -0.08),
        4.5,
        0.44,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "harbinger",
        Vec3::new(18.0 + 36.0 * u, -20.0, 36.0),
        19.0,
        Vec3::new(0.03, 1.30, -0.06),
        4.4,
        0.42,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "omen",
        Vec3::new(44.0 + 44.0 * u, 11.0, 18.0),
        13.0,
        Vec3::new(0.02, 1.33, -0.10),
        4.6,
        0.50,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "omen",
        Vec3::new(-74.0 + 42.0 * u, -12.0, -18.0),
        12.5,
        Vec3::new(0.01, 1.31, -0.09),
        4.5,
        0.48,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "punisher",
        Vec3::new(66.0 + 54.0 * u, -5.0, 28.0),
        6.4,
        Vec3::new(0.02, 1.35, -0.14),
        4.9,
        0.62,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "punisher",
        Vec3::new(12.0 + 52.0 * u, 26.0, 26.0),
        6.0,
        Vec3::new(-0.01, 1.32, -0.11),
        4.8,
        0.60,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "punisher",
        Vec3::new(-28.0 + 50.0 * u, -24.0, 14.0),
        5.8,
        Vec3::new(0.03, 1.30, -0.12),
        4.8,
        0.58,
        Vec3::ZERO,
    );

    s.light(Vec3::new(18.0, 12.0, 26.0), 62.0, Vec3::new(1.85, 1.12, 0.42));
    s.light(Vec3::new(-26.0, -14.0, 20.0), 54.0, Vec3::new(1.42, 0.62, 0.24));
    s
}

/// 53: Krai Perun Triglavian Conduit — monumental Zirnitra dreadnought, Vigil (Leshak), Drekavac,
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
    add_ship(
        &mut s,
        "zirnitra",
        Vec3::new(-8.0 + 16.0 * u, 2.0, 0.0),
        70.0,
        Vec3::new(0.06, -1.16, 0.18),
        6.4,
        0.46,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "vigil",
        Vec3::new(-72.0 + 26.0 * u, 24.0, -48.0),
        34.0,
        Vec3::new(0.09, -1.20, 0.28),
        5.8,
        0.54,
        Vec3::ZERO,
    );
    add_ship(
        &mut s,
        "drekavac",
        Vec3::new(48.0 - 32.0 * u, -20.0 + 4.0 * u, 38.0),
        20.0,
        Vec3::new(-0.04, -1.24, 0.22),
        5.6,
        0.62,
        Vec3::ZERO,
    );
    add_ship(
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
