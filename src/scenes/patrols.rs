use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::{Actor, BeamStyle, BurstStyle, Scene, Viewpoint, euler_yxz};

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

pub fn sovereign(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(183.0, 46.0, 111.0).lerp(Vec3::new(137.0, 13.0, -64.0), u), Vec3::new(0.0, 0.0, 5.0), 37.0, -0.19 + 0.23 * u),
        sun: Vec3::new(0.24, 0.335, 0.935),
        sunlight: Vec3::new(8.67, 6.21, 4.35),
        sun_glare: 0.94,
        ambient: Vec3::new(0.12, 0.176, 0.265),
        bounce: Vec3::new(0.174, 0.264, 0.48),
        fill_axis: Vec3::new(0.65, -0.38, -0.9),
        sky: "a13",
        sky_tint: Vec3::new(0.56, 0.56, 0.64),
        sky_yaw: 0.64,
        stars: 0.6,
        exposure: 1.04,
        bloom: 0.14,
        seconds: u * 37.0,
        ..Default::default()
    };
    s.add("ab2", Vec3::ZERO, 72.0, Vec3::new(0.0, 0.0, -0.06), 6.2);
    s.add("af1", Vec3::new(40.0, 13.0, 58.0 * u - 52.0), 6.0, Vec3::new(0.0, -0.24, -0.12), 5.5);
    s
}

pub fn corona(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-47.0, 24.0, 165.0).lerp(Vec3::new(39.0, 18.0, 175.0), u), Vec3::ZERO, 41.0, -0.12 + u * 0.19),
        sun: Vec3::new(-0.124, -0.054, -1.0),
        sunlight: Vec3::new(6.2, 10.3, 17.9),
        sun_glare: 0.76,
        disc: 0.244,
        spectral_type: "blue",
        ambient: Vec3::new(0.065, 0.11, 0.22),
        bounce: Vec3::new(0.052, 0.102, 0.165),
        fill_axis: Vec3::new(-0.49, 0.34, 0.6),
        sky: "c04",
        sky_tint: Vec3::new(0.79, 0.96, 1.27),
        sky_lift: Vec3::new(0.002, 0.005, 0.01),
        sky_yaw: 0.165,
        stars: 1.21,
        exposure: 1.0,
        bloom: 0.142,
        seconds: u * 42.0,
        ..Default::default()
    };
    s.add("stratios", Vec3::new(56.0 - 31.0 * u, -8.0, 0.0), 31.0, Vec3::new(0.02, -1.21, 0.12), 4.1);
    s.add("astero", Vec3::new(28.0 - 36.0 * u, -17.0, 32.0), 5.2, Vec3::new(0.01, -1.15, 0.06), 3.7);
    s.add("astero", Vec3::new(26.0 - 39.0 * u, 5.0, 19.0), 4.7, Vec3::new(0.0, -1.14, 0.09), 3.4);
    s
}

pub fn approach(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-46.0, 36.0, 135.0).lerp(Vec3::new(63.0, -8.0, 153.0), u), Vec3::new(-2.0, 2.0, 0.0), 39.0, 0.06 - u * 0.21),
        sun: Vec3::new(0.82, 0.23, -0.63),
        sunlight: Vec3::new(4.88, 6.7, 9.4),
        spectral_type: "blue",
        sun_glare: 0.49,
        ambient: Vec3::new(0.29, 0.399, 0.57),
        bounce: Vec3::new(0.38, 0.65, 0.83),
        fill_axis: Vec3::new(-0.32, 0.41, 0.86),
        sky: "c05",
        sky_tint: Vec3::new(0.94, 1.04, 1.27),
        sky_yaw: 0.247,
        stars: 1.22,
        exposure: 1.09,
        bloom: 0.162,
        seconds: 41.0 * u,
        ..Default::default()
    };
    s.add("cc3", Vec3::new(6.0, 0.0, 0.0), 61.0, Vec3::new(-0.071, 1.255, 0.18), 5.13);
    s.light(Vec3::new(-23.0, 12.0, 26.0), 48.0, Vec3::new(0.34, 1.49, 3.1));
    s.light(Vec3::new(28.0, 1.0, 15.0), 34.0, Vec3::new(2.16, 1.17, 0.34));
    s.add("raven", Vec3::new(-71.0 + 33.0 * u, 21.0, -54.0), 22.0, Vec3::new(0.04, 1.31, 0.15), 3.34);
    s.add("escort1", Vec3::new(-28.0 + 39.0 * u, -12.0, 33.0), 7.4, Vec3::new(0.053, 1.4, 0.08), 3.21);
    s
}

pub fn green_wing(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(112.0, 54.0, 124.0).lerp(Vec3::new(31.0, -2.0, 169.0), u), Vec3::new(-3.0, 4.0, 0.0), 41.0, -0.24 + 0.28 * u),
        sun: Vec3::new(-0.41, 0.57, 0.67),
        sunlight: Vec3::new(6.7, 7.91, 6.21),
        sun_glare: 0.47,
        ambient: Vec3::new(0.13, 0.28, 0.31),
        bounce: Vec3::new(0.131, 0.24, 0.313),
        fill_axis: Vec3::new(0.62, 0.41, -0.7),
        sky: "g01",
        sky_tint: Vec3::new(0.45, 0.61, 0.81),
        sky_yaw: 0.241,
        stars: 1.1,
        exposure: 1.05,
        bloom: 0.145,
        seconds: 43.0 * u,
        ..Default::default()
    };
    s.add("gc3", Vec3::new(9.0, 3.0, -5.0), 46.0, Vec3::new(0.04, -1.15, -0.18), 4.61);
    s.add("thanatos", Vec3::new(-64.0 - 32.0 * u, -18.0, -129.0), 65.0, Vec3::new(0.0, -1.25, -0.08), 3.37);
    s.planet("terra", Vec3::new(-3881.0, -3340.0, -2401.0), 2570.0, Vec3::new(0.032, 2.16 + 0.069 * u, -0.52), Some(Vec3::new(0.042, 0.38, 0.41)), Some(Vec3::new(0.7, 1.09, 0.93)), 0.6);
    s
}

pub fn outrider(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-98.0, 22.0, 142.0).lerp(Vec3::new(39.0, 53.0, 112.0), u), Vec3::new(3.0, 1.0, 0.0), 37.0, 0.19 - 0.2 * u),
        sun: Vec3::new(0.11, 0.27, -0.91),
        sunlight: Vec3::new(11.0, 5.32, 2.12),
        disc: 0.05,
        sun_glare: 0.79,
        ambient: Vec3::new(0.201, 0.258, 0.39),
        bounce: Vec3::new(0.165, 0.26, 0.46),
        fill_axis: Vec3::new(-0.67, -0.08, 0.95),
        sky: "m01",
        sky_tint: Vec3::new(1.07, 0.94, 0.9),
        sky_yaw: 0.19,
        stars: 1.27,
        exposure: 1.13,
        bloom: 0.131,
        seconds: 40.0 * u,
        ..Default::default()
    };
    s.add("mc1", Vec3::new(4.0, 0.0, 0.0), 51.0, Vec3::new(0.16, 1.21, 0.28), 5.2);
    s.add("mc1", Vec3::new(-48.0 + 22.0 * u, 15.0, -51.0), 28.0, Vec3::new(0.04, 1.07, 0.24), 4.56);
    s.planet("selene", Vec3::new(2320.0, -3468.0, -4720.0), 2330.0, Vec3::new(0.27, 1.91 + u * 0.06, -0.12), None, Some(Vec3::new(0.72, 0.39, 0.27)), 0.942);
    s
}

pub fn redshift(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(117.0, -49.0, 125.0).lerp(Vec3::new(-12.0, 28.0, 155.0), u), Vec3::new(2.0, -2.0, -2.0), 36.0, 0.062 - 0.22 * u),
        sun: Vec3::new(-0.87, -0.1, -0.36),
        sunlight: Vec3::new(9.24, 2.7, 1.34),
        sun_glare: 0.87,
        spectral_type: "ember",
        ambient: Vec3::new(0.164, 0.16, 0.23),
        bounce: Vec3::new(0.159, 0.26, 0.41),
        fill_axis: Vec3::new(0.716, 0.46, 0.9),
        sky: "c02",
        sky_tint: Vec3::new(0.96, 0.42, 0.54),
        sky_yaw: 0.652,
        stars: 1.22,
        exposure: 1.13,
        bloom: 0.184,
        seconds: u * 41.0,
        ..Default::default()
    };
    s.add("tgc", Vec3::new(2.0, 0.0, 1.0), 57.0, Vec3::new(-0.24, -1.41, 0.13), 6.38);
    s.light(Vec3::new(-26.0, 26.0, 21.0), 54.0, Vec3::new(0.71, 1.12, 2.3));
    s.add("vigil", Vec3::new(116.0 - 52.0 * u, -6.0, -122.0), 69.0, Vec3::new(0.09, -1.36, 0.29), 3.87);
    s.light(Vec3::new(30.0, 5.0, 10.0), 40.0, Vec3::new(4.7, 0.199, 0.036));
    s
}

pub fn stratios(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-111.0, 109.0, 117.0).lerp(Vec3::new(13.0, 55.0, 164.0), u), Vec3::new(-3.0, 0.0, 0.0), 42.0, 0.18 - 0.24 * u),
        sun: Vec3::new(0.81, 0.12, -0.71),
        sunlight: Vec3::new(3.9, 3.25, 2.65),
        sun_glare: 0.51,
        disc: 0.033,
        ambient: Vec3::new(0.113, 0.125, 0.196),
        bounce: Vec3::new(0.08, 0.154, 0.213),
        fill_axis: Vec3::new(-0.69, -0.21, 0.44),
        sky: "g02",
        sky_tint: Vec3::new(0.93, 0.95, 0.97),
        sky_yaw: 0.21,
        stars: 0.98,
        exposure: 1.16,
        bloom: 0.129,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("stratios", Vec3::new(-1.0, -2.0, 0.0), 53.0, Vec3::new(0.05, -1.12, -0.29), 3.0);
    s.light(Vec3::new(-12.0, 21.0, 9.0), 44.0, Vec3::new(0.88, 0.61, 0.45));
    s.add("astero", Vec3::new(21.0 - 49.0 * u, -1.0, 31.0 - 5.0 * u), 7.5, Vec3::new(0.06, -1.65, -0.24), 3.1);
    s.planet("terra", Vec3::new(3496.0, -3132.0, -3070.0), 2380.0, Vec3::new(0.25, 0.23 + 0.068 * u, 0.52), Some(Vec3::new(0.042, 0.28, 0.52)), Some(Vec3::new(0.91, 0.91, 0.96)), 1.0);
    s
}

pub fn machariel(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(106.0, 23.0, 159.0).lerp(Vec3::new(-47.0, -19.0, 147.0), u), Vec3::new(7.0, 2.0, 2.0), 35.0, 0.14 - u * 0.15),
        sun: Vec3::new(-0.67, 0.35, 0.11),
        sunlight: Vec3::new(5.1, 3.74, 2.6),
        sun_glare: 0.55,
        ambient: Vec3::new(0.11, 0.14, 0.22),
        bounce: Vec3::new(0.115, 0.21, 0.37),
        fill_axis: Vec3::new(0.6, -0.4, 0.71),
        sky: "j01",
        sky_tint: Vec3::new(1.015, 1.18, 1.31),
        sky_yaw: 0.087,
        stars: 1.84,
        exposure: 1.07,
        bloom: 0.186,
        seconds: u * 46.0,
        ..Default::default()
    };
    s.add("machariel", Vec3::ZERO, 67.0, Vec3::new(0.05, 1.24, -0.37), 4.56);
    s.add("machariel", Vec3::new(-65.0 + 32.0 * u, -24.0, -81.0), 37.0, Vec3::new(0.13, 1.26, -0.41), 3.28);
    s.add("machariel", Vec3::new(-124.0 + 45.0 * u, 14.0, -139.0), 31.0, Vec3::new(0.17, 1.24, -0.53), 3.0);
    s.light(Vec3::new(-29.0, -8.0, 11.0), 47.0, Vec3::new(1.34, 0.45, 0.126));
    s.light(Vec3::new(21.0, 8.0, 25.0), 46.0, Vec3::new(0.31, 0.72, 1.44));
    s
}

pub fn triglavian(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-64.0, 42.0, 147.0).lerp(Vec3::new(84.0, 13.0, 146.0), u), Vec3::new(9.0, 1.0, 0.0), 39.0, -0.08 + u * 0.23),
        sun: Vec3::new(0.23, 0.036, -1.0),
        sunlight: Vec3::new(12.7, 1.98, 0.63),
        sun_glare: 0.89,
        disc: 0.158,
        spectral_type: "ember",
        ambient: Vec3::new(0.16, 0.226, 0.355),
        bounce: Vec3::new(0.215, 0.29, 0.46),
        fill_axis: Vec3::new(-0.35, 0.46, 0.86),
        sky: "m01",
        sky_tint: Vec3::new(0.89, 0.44, 0.34),
        sky_yaw: 0.373,
        stars: 0.78,
        sky_lift: Vec3::new(0.009, 0.002, 0.002),
        exposure: 1.06,
        bloom: 0.161,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("vigil", Vec3::new(-6.0, 2.0, 0.0), 59.0, Vec3::new(0.213, -1.19, 0.76), 5.64);
    s.light(Vec3::new(-17.0, 29.0, 22.0), 51.0, Vec3::new(1.09, 2.13, 3.97));
    s.add("tgc", Vec3::new(59.0 - 57.0 * u, -7.0, 53.0), 15.0, Vec3::new(-0.01, -1.35, 0.18), 5.24);
    s.light(Vec3::new(1.0, -3.0, 13.0), 45.0, Vec3::new(8.13, 0.195, 0.071));
    s
}

/// Placid Gas Giant Horizon — Sisters of EVE Nestor, Stratios & 2× Astero banking dynamically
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

/// Thera Wormhole Anomaly — Stratios & Astero drifting cautiously before a pulsing cyan-violet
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

/// Pure Blind Mordu's Legion — razor-flat Barghest flanked by 2× Orthrus & 2× Garmur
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

/// Aridia Deep-Space Hauler — gilded Amarr Providence jump freighter escorted by 2× Harbinger,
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
