use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::traffic::{
    Lane, PortTraffic, traffic_at_jita, traffic_at_keep, traffic_at_yard,
};
use crate::scenes::{Actor, Beam, BeamStyle, BurstStyle, Scene, Viewpoint, euler_yxz};

fn smoothstep(start: f32, end: f32, t: f32) -> f32 {
    let f = ((t - start) / (end - start)).clamp(0.0, 1.0);
    f * f * (3.0 - 2.0 * f)
}

fn aim_rot(dir: Vec3, roll: f32) -> Vec3 {
    let d = dir.normalize_or_zero();
    if d.length_squared() < 1e-6 {
        return Vec3::new(0.0, 0.0, roll);
    }
    Vec3::new(-d.y.clamp(-1.0, 1.0).asin(), d.x.atan2(d.z), roll)
}

#[allow(clippy::too_many_arguments)]
fn add_ship(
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

pub fn citadel(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-174.0, 61.0, 205.0).lerp(Vec3::new(7.0, 19.0, 232.0), u), Vec3::new(0.0, 4.0, 0.0), 50.0, 0.2 - u * 0.38),
        sun: Vec3::new(-0.55, 0.37, 0.63),
        sunlight: Vec3::new(5.9, 4.45, 2.95),
        ambient: Vec3::new(0.091, 0.158, 0.24),
        bounce: Vec3::new(0.095, 0.17, 0.31),
        fill_axis: Vec3::new(0.6, -0.18, 0.39),
        sky: "a03",
        sky_tint: Vec3::new(0.84, 0.79, 0.82),
        sky_yaw: 0.63,
        stars: 1.04,
        exposure: 1.12,
        bloom: 0.137,
        seconds: u * 39.0,
        ..Default::default()
    };
    s.add("as7", Vec3::ZERO, 96.0, Vec3::new(0.04, -1.14, 0.09), 7.9);
    s.add("ab2", Vec3::new(-68.0 + 92.0 * u, -8.0, 111.0), 14.0, Vec3::new(0.09, 1.73, 0.08), 6.0);
    let mut transit = PortTraffic::new(&mut s, Mat4::IDENTITY, 43.0 * u);
    transit.patrol(Vec3::new(-220.0, 33.0, 89.0), Vec3::new(210.0, -44.0, 96.0), Vec3::new(0.0, 9.0, 28.0), 54.0, 7.0);
    transit.line(Lane::new(Vec3::new(189.0, 13.0, -128.0), Vec3::new(105.0, -31.0, 30.0), Vec3::new(74.0, -48.0, 113.0), Vec3::new(-196.0, 5.0, 147.0)), true, 79.0, 17.0, 7, true, false, false);
    transit.line(Lane::new(Vec3::new(-183.0, 19.0, -178.0), Vec3::new(-143.0, 3.0, -29.0), Vec3::new(-92.0, 7.0, 91.0), Vec3::new(182.0, 54.0, 137.0)), false, 68.0, 13.0, 7, false, false, false);
    s
}

pub fn jita(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(103.0, 62.0, 118.0).lerp(Vec3::new(120.0, 29.0, 12.0), u), Vec3::new(-13.0, 27.0, 6.0).lerp(Vec3::new(5.0, 30.0, 15.0), u), 47.0, 0.115 - 0.18 * u),
        sun: Vec3::new(-0.62, 0.35, -0.18),
        sunlight: Vec3::new(7.2, 7.68, 8.66),
        sun_glare: 0.74,
        ambient: Vec3::new(0.096, 0.205, 0.34),
        bounce: Vec3::new(0.18, 0.248, 0.34),
        fill_axis: Vec3::new(0.31, 0.25, 0.94),
        sky: "c01",
        sky_tint: Vec3::new(0.86, 1.0, 1.23),
        sky_yaw: 0.45,
        stars: 0.46,
        exposure: 1.07,
        bloom: 0.15,
        seconds: u * 44.0,
        shadow_size: 110.0,
        ..Default::default()
    };
    s.planet("terra", Vec3::new(-4690.0, -3800.0, -3300.0), 3750.0, Vec3::new(0.18, 4.46 + u * 0.12, 0.28), Some(Vec3::new(0.025, 0.3, 0.71)), Some(Vec3::new(0.42, 0.72, 0.98)), 0.65);
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 4.07);
    traffic_at_jita(&mut s, u * 42.0 + 11.0);
    s.add("leviathan", Vec3::new(78.0, 44.0, -21.0).lerp(Vec3::new(64.0, 41.0, 14.0), u), 10.5, Vec3::new(0.04, -0.31, 0.1), 2.8);
    // Subtle authentic Caldari Navy cyan undock & trade-bay bounce lights (matching in-game Jita 4-4)
    s.light(Vec3::new(35.0, 42.0, 0.0), 42.0, Vec3::new(0.20, 0.65, 1.15));
    s.light(Vec3::new(-4.0, 54.0, 17.0), 38.0, Vec3::new(0.18, 0.85, 1.10));
    s.light(Vec3::new(18.0, 27.0, 38.0), 34.0, Vec3::new(0.45, 0.68, 0.95));
    s
}

pub fn keepstar(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(94.0, 27.0, 202.0).lerp(Vec3::new(-81.0, 9.0, 155.0), u), Vec3::new(-18.0, 8.0, 0.0).lerp(Vec3::new(-11.0, 5.0, 8.0), u), 44.0, -0.16 + 0.19 * u),
        sun: Vec3::new(0.19, 0.158, -1.0),
        sunlight: Vec3::new(11.5, 5.47, 2.03),
        sun_glare: 0.84,
        disc: 0.025,
        ambient: Vec3::new(0.143, 0.205, 0.39),
        bounce: Vec3::new(0.17, 0.31, 0.52),
        fill_axis: Vec3::new(-0.65, 0.09, 0.92),
        sky: "g01",
        sky_tint: Vec3::new(0.71, 0.79, 0.93),
        sky_yaw: 0.63,
        stars: 0.5,
        exposure: 1.16,
        bloom: 0.155,
        seconds: u * 40.0,
        shadow_size: 110.0,
        ..Default::default()
    };
    s.planet("gas", Vec3::new(-2950.0, -1706.0, -4412.0), 1945.0, Vec3::new(-0.13, 0.42 + 0.056 * u, 0.4), Some(Vec3::new(0.11, 0.27, 0.67)), Some(Vec3::new(0.46, 0.71, 1.0)), 1.0);
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::new(0.03, 0.62, -0.09), 5.15);
    traffic_at_keep(&mut s, u * 42.0 + 14.0);
    s.add("nyx", Vec3::new(-80.0, -9.0, 92.0).lerp(Vec3::new(-16.0, -7.0, 88.0), u), 12.0, Vec3::new(0.14, 1.75, 0.18), 3.4);
    s.light(Vec3::new(0.0, 14.0, 32.0), 75.0, Vec3::new(0.22, 0.45, 0.95));
    s.light(Vec3::new(14.0, -7.0, 45.0), 36.0, Vec3::new(1.15, 0.62, 0.28));
    s
}

pub fn assembly_plant(u: f32) -> Scene {
    let t = u - 0.5;
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(38.0 * t, -13.0 + 9.0 * t, 218.0 - 22.0 * t), Vec3::new(8.0 * t, 0.0, 0.0), 34.0, -0.022 * t),
        sun: Vec3::new(0.42, 0.28, 0.96),
        sunlight: Vec3::new(1.64, 1.88, 2.48),
        sun_glare: 0.48,
        spectral_type: "white",
        ambient: Vec3::new(0.24, 0.37, 0.49),
        bounce: Vec3::new(0.228, 0.363, 0.48),
        fill_axis: Vec3::new(-0.52, 0.03, 0.96),
        sky: "c02",
        sky_tint: Vec3::new(0.88, 0.94, 1.04),
        sky_yaw: 0.16,
        stars: 0.55,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        exposure: 1.02,
        bloom: 0.115,
        mist: Vec3::new(0.018, 0.024, 0.032),
        density: 0.00065,
        shadow_center: Vec3::new(-57.0, -13.0, 0.0),
        shadow_size: 109.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.planet("selene", Vec3::new(1340.0, -90.0, -4880.0), 1520.0, Vec3::new(0.06, -0.18 + u * 0.012, -0.34), None, Some(Vec3::new(0.92, 0.97, 1.05)), 1.05);
    s.planet("gas", Vec3::new(-2580.0, -240.0, -10300.0), 545.0, Vec3::new(0.14, 1.3 + 0.058 * u, 0.04), Some(Vec3::new(0.18, 0.16, 0.11)), Some(Vec3::new(1.00, 0.96, 0.84)), 1.15);
    s.add("jita", Vec3::new(-64.0, -7.0, 0.0), 85.0, Vec3::new(0.0, 1.56, 0.0), 3.10);
    s.add_ex("port1", Vec3::new(148.0, 10.0, -428.0), Vec3::splat(88.0), Vec3::new(0.17, 6.015, -0.05), 4.8, Vec3::new(0.92, 0.95, 0.96), false);
    s.light(Vec3::new(-34.0, 18.0, 12.0), 24.0, Vec3::new(0.18, 0.65, 0.95));
    s.light(Vec3::new(-79.0, 16.0, 9.0), 24.0, Vec3::new(0.15, 0.55, 0.82));
    s.light(Vec3::new(-45.0, 23.0, 15.0), 32.0, Vec3::new(0.24, 0.45, 0.68));
    traffic_at_jita(&mut s, u * 42.0);
    s
}

pub fn fortress(u: f32) -> Scene {
    let t = u - 0.5;
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-107.0 * t, -36.0 + 19.0 * t, 382.0 - 44.0 * t), Vec3::new(-2.0 + 4.0 * t, -11.0, 0.0), 38.0, -0.06 * t),
        sun: Vec3::new(0.53, -0.21, 0.96),
        sunlight: Vec3::new(3.92, 4.02, 4.36),
        sun_glare: 0.46,
        ambient: Vec3::new(0.166, 0.171, 0.21),
        bounce: Vec3::new(0.41, 0.426, 0.467),
        fill_axis: Vec3::new(-0.98, -0.17, -0.14),
        sky: "a01",
        sky_tint: Vec3::new(1.15, 1.61, 2.72),
        sky_yaw: 0.509,
        stars: 1.48,
        sky_lift: Vec3::new(0.0045, 0.0025, 0.002),
        exposure: 1.03,
        bloom: 0.106,
        seconds: 43.0 * u,
        shadow_size: 107.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::new(0.0, 2.667, 0.0), 2.31);
    traffic_at_keep(&mut s, u * 42.0);
    s
}

pub fn undock(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(36.0, 20.0, 89.0).lerp(Vec3::new(12.0, 16.0, 65.0), u), Vec3::new(1.0, 15.0, 40.0).lerp(Vec3::new(8.0, 12.0, 47.0), u), 35.0, 0.06 - u * 0.1),
        sun: Vec3::new(-0.86, 0.49, 0.38),
        sunlight: Vec3::new(3.6, 4.44, 5.6),
        sun_glare: 0.57,
        spectral_type: "white",
        ambient: Vec3::new(0.29, 0.46, 0.64),
        bounce: Vec3::new(0.21, 0.31, 0.49),
        fill_axis: Vec3::new(0.53, -0.16, 0.92),
        sky: "c02",
        sky_tint: Vec3::new(0.95, 1.00, 1.08),
        sky_yaw: 0.40,
        stars: 0.72,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        exposure: 1.08,
        bloom: 0.125,
        mist: Vec3::new(0.022, 0.032, 0.044),
        density: 0.00085,
        shadow_center: Vec3::new(9.0, 16.0, 45.0),
        shadow_size: 56.0,
        seconds: u * 41.0,
        ..Default::default()
    };
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 2.95);
    s.light(Vec3::new(7.3, 12.5, 36.0), 15.0, Vec3::new(0.18, 0.72, 1.10));
    s.light(Vec3::new(3.0, 16.0, 47.0), 11.0, Vec3::new(0.12, 0.48, 0.72));
    s.light(Vec3::new(-9.0, 22.0, 33.0), 16.0, Vec3::new(0.14, 0.55, 0.92));
    traffic_at_jita(&mut s, u * 41.0);
    s
}

pub fn flight_deck(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-49.0, -5.0, -113.0).lerp(Vec3::new(23.0, -25.0, -93.0), u), Vec3::new(6.0, -11.0, -23.0).lerp(Vec3::new(-4.0, -16.0, -29.0), u), 37.0, -0.066 + u * 0.16),
        sun: Vec3::new(-0.93, 0.245, -0.127),
        sunlight: Vec3::new(4.9, 4.22, 3.65),
        sun_glare: 0.51,
        ambient: Vec3::new(0.09, 0.158, 0.295),
        bounce: Vec3::new(0.162, 0.27, 0.48),
        fill_axis: Vec3::new(0.62, -0.34, -0.86),
        sky: "a04",
        sky_tint: Vec3::new(0.65, 0.63, 0.79),
        sky_yaw: 0.22,
        stars: 0.73,
        exposure: 1.06,
        bloom: 0.19,
        mist: Vec3::new(0.025, 0.04, 0.069),
        density: 0.00085,
        shadow_center: Vec3::new(0.0, -9.0, -13.0),
        shadow_size: 89.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::ZERO, 4.48);
    s.light(Vec3::new(12.0, -17.0, -33.0), 30.0, Vec3::new(3.3, 1.06, 0.31));
    s.light(Vec3::new(-15.0, -12.0, -36.0), 39.0, Vec3::new(0.27, 2.19, 4.46));
    s.light(Vec3::new(0.0, -25.0, -36.0), 31.0, Vec3::new(0.31, 1.23, 2.36));
    traffic_at_keep(&mut s, u * 43.0 + 35.0);
    s
}

pub fn convoy(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(-0.56, 0.69, -0.57),
        sunlight: Vec3::new(3.12, 3.92, 4.66),
        sun_glare: 0.72,
        spectral_type: "blue",
        ambient: Vec3::new(0.215, 0.316, 0.51),
        bounce: Vec3::new(0.265, 0.463, 0.74),
        fill_axis: Vec3::new(0.83, -0.13, 0.31),
        sky: "c02",
        sky_yaw: 0.16,
        stars: 1.05,
        sky_tint: Vec3::new(0.88, 0.94, 1.04),
        exposure: 1.08,
        bloom: 0.110,
        mist: Vec3::new(0.018, 0.026, 0.038),
        density: 0.00085,
        shadow_center: Vec3::new(19.0, 13.0, 58.0),
        shadow_size: 76.0,
        seconds: 41.0 * u,
        ..Default::default()
    };
    s.add("jita", Vec3::ZERO, 84.0, Vec3::ZERO, 2.75);
    s.planet("selene", Vec3::new(-3940.0, -1640.0, 1020.0), 2630.0, Vec3::new(-0.4, 1.06 + u * 0.032, 0.17), None, Some(Vec3::new(0.90, 0.94, 0.99)), 1.05);
    s.light(Vec3::new(7.3, 12.5, 36.0), 15.0, Vec3::new(0.18, 0.68, 1.08));
    s.light(Vec3::new(4.0, 18.0, 47.0), 16.0, Vec3::new(0.12, 0.48, 0.85));
    s.light(Vec3::new(21.0, 16.0, 33.0), 16.0, Vec3::new(0.95, 0.42, 0.18));
    traffic_at_jita(&mut s, 13.0 + 20.0 * u);
    if let Some(ship) = s.actors.iter().find(|a| a.mesh == "charon") {
        let heading = ship.world.transform_vector3(Vec3::Z).normalize_or_zero();
        let across = Vec3::Y.cross(heading).normalize_or_zero();
        let a = 0.27 + 1.37 * u;
        let center = ship.world.w_axis.truncate();
        let eye = center + (across * a.sin() + heading * a.cos()) * (12.1 - 4.7 * u) + Vec3::Y * (2.83 - 1.48 * u);
        s.camera = Viewpoint::new(eye, center + heading * (0.35 - u) + Vec3::Y * 0.39, 34.0, 0.064 - u * 0.15);
    }
    s
}

pub fn final_approach(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(0.94, 0.358, -0.118),
        sunlight: Vec3::new(4.03, 3.45, 2.91),
        sun_glare: 0.8,
        ambient: Vec3::new(0.15, 0.231, 0.378),
        bounce: Vec3::new(0.12, 0.23, 0.45),
        fill_axis: Vec3::new(-0.92, -0.18, -0.31),
        sky: "a03",
        sky_yaw: 0.18,
        stars: 1.15,
        sky_tint: Vec3::new(0.64, 0.62, 0.67),
        exposure: 1.01,
        bloom: 0.151,
        mist: Vec3::new(0.038, 0.055, 0.081),
        density: 0.00124,
        shadow_center: Vec3::new(-22.0, -18.0, -36.0),
        shadow_size: 87.0,
        seconds: u * 43.0,
        ..Default::default()
    };
    s.add("keepstar", Vec3::ZERO, 72.0, Vec3::ZERO, 3.18);
    s.light(Vec3::new(11.0, -17.0, -33.0), 28.0, Vec3::new(0.45, 1.52, 2.86));
    s.light(Vec3::new(-14.0, -16.0, -33.0), 17.0, Vec3::new(0.37, 1.73, 3.52));
    s.light(Vec3::new(-9.0, -23.0, -38.0), 23.0, Vec3::new(3.08, 1.15, 0.29));
    traffic_at_keep(&mut s, 61.0 + 28.58 * u);
    if let Some(ship) = s.actors.iter().find(|a| a.mesh == "charon" && a.world.w_axis.x < 0.0) {
        let center = ship.world.w_axis.truncate();
        let heading = ship.world.transform_vector3(Vec3::Z).normalize_or_zero();
        let across = Vec3::Y.cross(heading).normalize_or_zero();
        let a = -1.06 + 0.47 * u;
        let eye = center + (across * a.sin() - heading * a.cos()) * (9.16 - 0.48 * u) + Vec3::Y * (2.6 + 0.42 * u);
        s.camera = Viewpoint::new(eye, center + heading * (1.3 + u) + Vec3::Y * 0.69, 39.0, -0.12 + 0.16 * u);
    }
    s
}

pub fn yard(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(Vec3::new(-82.0, 49.0, 159.0).lerp(Vec3::new(58.0, 18.0, 137.0), u), Vec3::new(-8.0, -1.0, 18.0).lerp(Vec3::new(12.0, -2.0, 15.0), u), 40.0, 0.094 - 0.24 * u),
        sun: Vec3::new(-0.61, 0.39, -0.94),
        sunlight: Vec3::new(5.4, 3.3, 2.14),
        sun_glare: 1.13,
        disc: 0.039,
        ambient: Vec3::new(0.218, 0.34, 0.58),
        bounce: Vec3::new(0.144, 0.243, 0.442),
        fill_axis: Vec3::new(0.54, 0.13, 0.82),
        sky: "g02",
        sky_yaw: 0.32,
        stars: 1.16,
        sky_tint: Vec3::new(0.72, 0.72, 0.82),
        sky_lift: Vec3::new(0.003, 0.006, 0.012),
        exposure: 1.08,
        bloom: 0.16,
        mist: Vec3::new(0.048, 0.067, 0.113),
        density: 0.0014,
        shadow_center: Vec3::new(0.0, 0.0, 14.0),
        shadow_size: 119.0,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("port9", Vec3::ZERO, 93.0, Vec3::ZERO, 2.51);
    s.planet("tundra", Vec3::new(1230.0, -1170.0, -3070.0), 1680.0, Vec3::new(0.73, -0.97 + u * 0.078, 0.19), Some(Vec3::new(0.071, 0.155, 0.28)), Some(Vec3::new(0.58, 0.75, 0.95)), 1.11);
    s.light(Vec3::new(11.0, 5.0, 22.0), 30.0, Vec3::new(0.33, 2.11, 3.26));
    s.light(Vec3::new(-18.0, 0.0, 44.0), 39.0, Vec3::new(3.71, 0.92, 0.31));
    s.light(Vec3::new(0.0, 24.0, -6.0), 45.0, Vec3::new(0.41, 1.61, 3.44));
    traffic_at_yard(&mut s, 12.0 + u * 38.0);
    s
}

pub fn service(u: f32) -> Scene {
    let mut s = Scene {
        sun: Vec3::new(0.61, 0.73, -0.39),
        sunlight: Vec3::new(4.71, 3.65, 2.65),
        sun_glare: 0.67,
        ambient: Vec3::new(0.164, 0.255, 0.43),
        bounce: Vec3::new(0.21, 0.376, 0.48),
        fill_axis: Vec3::new(-0.6, -0.25, 0.84),
        sky: "c04",
        sky_yaw: 0.46,
        stars: 1.34,
        sky_tint: Vec3::new(0.9, 0.95, 1.17),
        exposure: 1.12,
        bloom: 0.139,
        mist: Vec3::new(0.042, 0.066, 0.095),
        density: 0.00281,
        shadow_center: Vec3::new(22.0, 6.0, 62.0),
        shadow_size: 29.0,
        seconds: 42.0 * u,
        ..Default::default()
    };
    s.add("port9", Vec3::ZERO, 93.0, Vec3::ZERO, 2.18);
    s.planet("gas", Vec3::new(-1860.0, -1240.0, -3620.0), 1880.0, Vec3::new(0.72, 0.33 + u * 0.035, 0.5), Some(Vec3::new(0.15, 0.097, 0.055)), Some(Vec3::new(0.78, 0.61, 0.51)), 0.86);
    s.light(Vec3::new(11.0, 5.0, 22.0), 32.0, Vec3::new(0.34, 1.98, 3.41));
    traffic_at_yard(&mut s, 9.0 + u * 40.0);

    let throttle = smoothstep(0.76, 0.97, u);
    let departure = (u - 0.756).max(0.0);
    let run = departure * departure * 106.0;
    let berth = Mat4::from_translation(Vec3::new(26.0, 6.0, 69.0)) * Mat4::from_rotation_y(-1.23);
    let size = 4.2f32;
    let hold = berth * Mat4::from_translation(Vec3::new(0.0, 0.0, run)) * Mat4::from_scale(Vec3::splat(size));
    s.actors.push(Actor {
        mesh: "obelisk",
        skin: None,
        world: hold,
        glow: 2.51,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.037 + 0.83 * throttle,
        bend: Vec3::ZERO,
    });
    for k in 0..3 {
        let kf = k as f32;
        let f = u - kf * 0.043;
        let start = 1.0 - smoothstep(0.028, 0.226, f);
        let stop = smoothstep(0.622, 0.884, f);
        let target_y = 0.197 - kf * 0.343;
        let sweep = smoothstep(0.19, 0.63, f);
        let line = if k == 1 { 1.0 - sweep } else { sweep };
        let contact = hold.transform_point3(Vec3::new(0.712, target_y + 0.024 * (53.0 * f + 2.0 * kf).sin(), -0.164 + 0.623 * line));
        let p = Vec3::new(
            1.37 + 0.14 * kf + 0.27 * start + 0.67 * stop + 0.041 * (TAU * (f * 1.4 + 0.3 * kf)).sin(),
            target_y + 0.084 * kf + 0.122 * (6.0 * f + kf * 2.0).sin() + (1.0 - kf) * (0.36 * start + 0.45 * stop),
            -0.39 + line * 0.72 - 1.46 * start - 2.21 * stop + 0.067 * (f * TAU).cos(),
        );
        let drone = berth.transform_point3(p * size);
        let forward = (contact - drone).normalize_or_zero();
        let heading = euler_yxz(Vec3::new(
            -forward.y.clamp(-1.0, 1.0).asin(),
            forward.x.atan2(forward.z),
            0.19 * (7.0 * f + kf * 4.0).sin(),
        ));
        let length = 0.51f32;
        let craft = Mat4::from_translation(drone) * heading * Mat4::from_scale(Vec3::splat(length));
        s.actors.push(Actor {
            mesh: "welder",
            skin: None,
            world: craft,
            glow: 2.3,
            colour: Vec3::ONE,
            casts: true,
            surface: None,
            throttle: 0.136 + 0.23 * (start + stop),
            bend: Vec3::ZERO,
        });
        let active = smoothstep(0.181, 0.208, f) * (1.0 - smoothstep(0.592, 0.63, f));
        let power = active * (0.84 + 0.16 * (TAU * (14.0 * f + kf * 0.33)).sin());
        s.beams.push(Beam::repair(
            drone + forward * (length * 0.56),
            contact,
            power,
            kf * 0.31,
        ));
        s.light(contact - forward * 0.26, 1.78, Vec3::new(0.42, 5.9, 8.29) * power);
    }
    let tender = berth
        * Mat4::from_translation(Vec3::new(4.8 + 0.53 * (4.0 * u).sin(), 2.7 + 0.18 * (8.0 * u).cos(), -5.81 + 1.34 * (3.0 * u).sin()))
        * Mat4::from_rotation_y(-0.48)
        * Mat4::from_scale(Vec3::splat(0.68));
    s.actors.push(Actor {
        mesh: "tender",
        skin: None,
        world: tender,
        glow: 2.6,
        colour: Vec3::ONE,
        casts: true,
        surface: None,
        throttle: 0.18,
        bend: Vec3::ZERO,
    });
    let angle = 0.859 + 1.06 * u;
    let radius = 19.44 - 3.3 * (u * PI).sin();
    let camera = berth.transform_point3(Vec3::new(angle.sin() * radius, 4.69 - 4.74 * u, angle.cos() * radius));
    let focus = berth.transform_point3(Vec3::new(1.94, 0.04, run * 0.65 - 0.15));
    s.camera = Viewpoint::new(camera, focus, 37.0, 0.083 - 0.151 * u);
    s
}

/// 40: Stargate Transit — The Forge Jump Gate
/// Caldari Stargate with glowing azure event horizon, periodic jump flashes, and two-way traffic streams.
pub fn stargate_transit(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(138.0, 44.0, 180.0).lerp(Vec3::new(-96.0, 18.0, 190.0), u),
            Vec3::new(0.0, 2.0, 0.0),
            42.0,
            -0.10 + 0.18 * u,
        ),
        sun: Vec3::new(-0.56, 0.42, 0.72),
        sunlight: Vec3::new(6.8, 7.6, 8.9),
        sun_glare: 0.70,
        disc: 0.025,
        spectral_type: "white",
        ambient: Vec3::new(0.12, 0.22, 0.36),
        bounce: Vec3::new(0.16, 0.28, 0.44),
        fill_axis: Vec3::new(0.42, 0.18, -0.86),
        sky: "c01",
        sky_tint: Vec3::new(0.84, 0.98, 1.22),
        sky_yaw: 0.36 + 0.02 * u,
        stars: 0.92,
        exposure: 1.07,
        bloom: 0.168,
        shadow_center: Vec3::ZERO,
        shadow_size: 160.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Caldari Stargate centered at origin
    let gate_rot = Vec3::new(0.05, 0.34, -0.04);
    let gate_mat = euler_yxz(gate_rot);
    let gate_axis = gate_mat.transform_vector3(Vec3::Z).normalize();
    s.add("gate_caldari", Vec3::ZERO, 92.0, gate_rot, 4.8);

    // Glowing Azure Event Horizon + Periodic Blue-White Jump Flashes
    let azure = Vec3::new(0.28, 0.80, 1.52);
    let jump_wave = (u * PI * 4.0).sin().abs().powi(6);
    let core_pulse = 0.88 + 0.14 * (u * TAU * 3.0).sin() + 0.75 * jump_wave;

    s.burst_with_light(
        Vec3::ZERO,
        25.0 + 12.0 * jump_wave,
        azure,
        1.85 * core_pulse,
        u * 1.3,
        BurstStyle::CynoFlare,
        150.0,
        1.05,
    );
    s.burst(
        Vec3::ZERO,
        14.0 + 8.0 * jump_wave,
        Vec3::new(0.75, 0.96, 1.40),
        1.95 + 1.45 * jump_wave,
        (u * 2.2).fract(),
        BurstStyle::CynoFlare,
    );
    s.burst(
        Vec3::ZERO,
        22.0 + 16.0 * jump_wave,
        Vec3::new(0.45, 0.92, 1.55),
        0.95 + 1.65 * jump_wave,
        (u * 4.0).fract(),
        BurstStyle::ShieldHit,
    );
    s.beam(
        -gate_axis * 42.0,
        gate_axis * 42.0,
        azure,
        0.95 + 1.35 * jump_wave,
        2.4 + 1.2 * jump_wave,
        1.1,
        0.2,
        BeamStyle::WarpPillar,
    );

    // Hero freighter decelerating smoothly into the gate & battlecruiser emerging out the opposite side
    let decel = 1.0 - (1.0 - u).powf(1.8);
    let freighter_pos = gate_mat.transform_point3(Vec3::new(14.0 - 12.0 * decel, -8.0 + 7.0 * decel, 118.0 - 94.0 * decel));
    let freighter_dir = (Vec3::ZERO - freighter_pos).normalize();
    add_ship(&mut s, "charon", freighter_pos, 18.0, freighter_dir, -0.05, 3.6, 0.18 + 0.35 * (1.0 - decel));

    let emerge_pos = gate_mat.transform_point3(Vec3::new(-16.0 - 24.0 * u, 6.0 + 10.0 * u, -26.0 - 98.0 * u));
    let emerge_dir = gate_mat.transform_vector3(Vec3::new(-0.24, 0.10, -0.96)).normalize();
    add_ship(&mut s, "caldari", emerge_pos, 12.5, emerge_dir, 0.12 - 0.08 * u, 4.1, 0.76);

    // Two-way PortTraffic streams decelerating into and accelerating out of the stargate
    let mut port = PortTraffic::new(&mut s, gate_mat, u * 42.0 + 7.0);
    // Inbound cargo/freighter convoy decelerating into the front aperture
    port.line(
        Lane::new(
            Vec3::new(6.0, 2.0, 22.0),
            Vec3::new(12.0, 6.0, 74.0),
            Vec3::new(68.0, 18.0, 138.0),
            Vec3::new(235.0, 48.0, 210.0),
        ),
        true,
        54.0,
        8.0,
        5,
        true,
        true,
        false,
    );
    // Outbound battleships/cruisers accelerating out of the front aperture
    port.line(
        Lane::new(
            Vec3::new(-8.0, -3.0, 20.0),
            Vec3::new(-18.0, -8.0, 68.0),
            Vec3::new(-82.0, -24.0, 124.0),
            Vec3::new(-240.0, -54.0, 195.0),
        ),
        false,
        42.0,
        14.0,
        6,
        false,
        false,
        false,
    );
    // Reverse-side inbound stream
    port.line(
        Lane::new(
            Vec3::new(-6.0, 4.0, -22.0),
            Vec3::new(-24.0, 12.0, -78.0),
            Vec3::new(-94.0, 28.0, -142.0),
            Vec3::new(-245.0, 56.0, -215.0),
        ),
        true,
        48.0,
        19.0,
        5,
        false,
        false,
        false,
    );
    // Reverse-side outbound cargo stream
    port.line(
        Lane::new(
            Vec3::new(9.0, -4.0, -22.0),
            Vec3::new(26.0, -14.0, -82.0),
            Vec3::new(92.0, -28.0, -146.0),
            Vec3::new(240.0, -44.0, -220.0),
        ),
        false,
        58.0,
        3.0,
        5,
        true,
        false,
        false,
    );
    // Caldari Navy gate security patrol sweeping overhead
    port.patrol(
        Vec3::new(-215.0, 58.0, 92.0),
        Vec3::new(215.0, 42.0, 96.0),
        Vec3::new(0.0, -18.0, -28.0),
        52.0,
        11.0,
    );

    s.light(gate_mat.transform_point3(Vec3::new(0.0, 24.0, 34.0)), 62.0, Vec3::new(0.24, 0.85, 1.65));
    s.light(gate_mat.transform_point3(Vec3::new(0.0, -24.0, -34.0)), 62.0, Vec3::new(0.24, 0.85, 1.65));
    s
}

/// 41: Fortizar Foundry — Perimeter Upwell Citadel
/// Massive Upwell Fortizar + distant Tatara with dense convoys, welder repair arcs, and a docked Chimera.
pub fn fortizar_foundry(u: f32) -> Scene {
    let mut s = Scene {
        camera: Viewpoint::new(
            Vec3::new(-166.0, 56.0, 214.0).lerp(Vec3::new(118.0, 18.0, 224.0), u),
            Vec3::new(-6.0, 4.0, 0.0).lerp(Vec3::new(14.0, -4.0, 4.0), u),
            41.0,
            0.09 - 0.17 * u,
        ),
        sun: Vec3::new(-0.74, 0.42, 0.52),
        sunlight: Vec3::new(4.4, 5.1, 6.2),
        sun_glare: 0.56,
        disc: 0.022,
        spectral_type: "white",
        ambient: Vec3::new(0.21, 0.31, 0.44),
        bounce: Vec3::new(0.19, 0.30, 0.43),
        fill_axis: Vec3::new(0.58, -0.14, 0.80),
        sky: "c02",
        sky_tint: Vec3::new(0.90, 0.96, 1.06),
        sky_yaw: 0.24 + 0.02 * u,
        sky_lift: Vec3::new(0.010, 0.014, 0.020),
        stars: 0.68,
        exposure: 1.05,
        bloom: 0.138,
        mist: Vec3::new(0.020, 0.028, 0.038),
        density: 0.00058,
        shadow_center: Vec3::new(6.0, -2.0, 8.0),
        shadow_size: 165.0,
        seconds: u * 42.0,
        ..Default::default()
    };

    // Main Upwell Fortizar Citadel & distant Tatara Refinery Complex
    let fort_pos = Vec3::new(-12.0, 0.0, 0.0);
    let fort_rot = Vec3::new(0.02, 0.58, -0.03);
    s.add("fortizar", fort_pos, 84.0, fort_rot, 3.85);
    s.add_ex(
        "tatara",
        Vec3::new(196.0, -28.0, -248.0),
        Vec3::splat(78.0),
        Vec3::new(0.05, -0.82, 0.04),
        3.4,
        Vec3::new(0.90, 0.94, 0.98),
        false,
    );

    // Docked Chimera Carrier tethered on the external capital slipway
    let chimera_pos = Vec3::new(46.0, -8.0, 38.0);
    let chimera_dir = Vec3::new(-0.82, 0.02, 0.57).normalize();
    add_ship(&mut s, "chimera", chimera_pos, 25.0, chimera_dir, 0.02, 3.3, 0.06);

    // 4x ORE Welder drones traversing the Chimera slipway hull with Beam::repair welding arcs
    let weld_col = Vec3::new(0.45, 1.05, 1.48);
    for k in 0..4 {
        let kf = k as f32;
        let sweep = (u * 1.4 + kf * 0.25).fract();
        let along = -9.0 + 18.0 * (0.5 - 0.5 * (sweep * TAU).cos());
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let y_lvl = if k < 2 { 4.8 } else { -4.4 };
        let contact = chimera_pos
            + chimera_dir * along
            + Vec3::new(side * 4.2, y_lvl, side * 3.0);
        let dpos = contact
            + Vec3::new(
                side * (5.2 + 0.9 * (u * 6.0 + kf).sin()),
                y_lvl.signum() * 3.8 + 0.8 * (u * 5.0 + kf * 1.4).cos(),
                side * 4.4,
            );
        let ddir = (contact - dpos).normalize();
        add_ship(&mut s, "welder", dpos, 2.3, ddir, 0.18 * (u * 7.0 + kf * 2.0).sin(), 3.2, 0.22);

        let arc_pwr = 0.72 + 0.28 * (u * TAU * 8.5 + kf * 1.7).sin();
        s.beams.push(Beam::repair(dpos + ddir * 1.25, contact, 1.15 * arc_pwr, kf * 0.27));
        s.burst(
            contact,
            2.6 * arc_pwr,
            weld_col,
            1.55 * arc_pwr,
            (u * 6.0 + kf * 0.31).fract(),
            BurstStyle::MuzzleFlash,
        );
        if k < 2 {
            s.light(contact - ddir * 0.8, 22.0, Vec3::new(0.38, 1.25, 1.85) * arc_pwr);
        }
    }

    // Dense Perimeter Trade & Industrial Convoys around the Fortizar
    let fort_local = Mat4::from_translation(fort_pos) * euler_yxz(fort_rot);
    let mut port = PortTraffic::new(&mut s, fort_local, u * 42.0 + 10.0);
    // Outbound freighter convoy
    port.line(
        Lane::new(
            Vec3::new(16.0, -14.0, 26.0),
            Vec3::new(34.0, -10.0, 82.0),
            Vec3::new(112.0, 14.0, 134.0),
            Vec3::new(285.0, 62.0, 185.0),
        ),
        false,
        58.0,
        12.0,
        5,
        true,
        true,
        false,
    );
    // Inbound industrial barges & freighters
    port.line(
        Lane::new(
            Vec3::new(-18.0, -14.0, 24.0),
            Vec3::new(-42.0, -18.0, 76.0),
            Vec3::new(-118.0, -28.0, 126.0),
            Vec3::new(-278.0, -64.0, 178.0),
        ),
        true,
        56.0,
        22.0,
        5,
        true,
        false,
        false,
    );
    // Fast commuter cruisers & frigates undocking upper-deck
    port.line(
        Lane::new(
            Vec3::new(8.0, 18.0, -22.0),
            Vec3::new(32.0, 28.0, -76.0),
            Vec3::new(98.0, 48.0, -138.0),
            Vec3::new(258.0, 84.0, -210.0),
        ),
        false,
        40.0,
        5.0,
        6,
        false,
        false,
        false,
    );
    // Through-traffic transit lane between Fortizar and Tatara
    port.line(
        Lane::new(
            Vec3::new(-220.0, 44.0, 165.0),
            Vec3::new(-64.0, 26.0, 72.0),
            Vec3::new(68.0, 6.0, -62.0),
            Vec3::new(225.0, -22.0, -225.0),
        ),
        false,
        66.0,
        17.0,
        6,
        false,
        false,
        true,
    );
    // Perimeter defense patrol
    port.patrol(
        Vec3::new(-235.0, 52.0, 118.0),
        Vec3::new(235.0, 28.0, 112.0),
        Vec3::new(0.0, -20.0, -26.0),
        54.0,
        6.0,
    );

    // Architectural Upwell cyan & warm slipway bounce lights
    s.light(fort_pos + Vec3::new(28.0, 16.0, 32.0), 68.0, Vec3::new(0.24, 0.78, 1.32));
    s.light(fort_pos + Vec3::new(-26.0, 22.0, 28.0), 62.0, Vec3::new(0.20, 0.65, 1.15));
    s.light(chimera_pos + Vec3::new(-10.0, 12.0, 14.0), 52.0, Vec3::new(1.15, 0.72, 0.34));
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
        skin: None,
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
            skin: None,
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
        skin: None,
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
