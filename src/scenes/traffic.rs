use glam::{Mat4, Vec3};
use std::f32::consts::{PI, TAU};

use crate::scenes::{Actor, Scene, euler_yxz};

#[derive(Clone, Copy)]
pub struct Lane {
    pub door: Vec3,
    pub guide: Vec3,
    pub clear: Vec3,
    pub exit: Vec3,
}

impl Lane {
    pub fn new(door: Vec3, guide: Vec3, clear: Vec3, exit: Vec3) -> Self {
        Self {
            door,
            guide,
            clear,
            exit,
        }
    }

    pub fn at(&self, t: f32) -> Vec3 {
        let s = 1.0 - t;
        self.door * (s * s * s)
            + self.guide * (3.0 * t * s * s)
            + self.clear * (3.0 * t * t * s)
            + self.exit * (t * t * t)
    }

    fn extension(phase: f32) -> f32 {
        let q = ((phase - 0.73) / 0.27).clamp(0.0, 1.0);
        154.0 * q * q * q / (1.022 - q)
    }

    pub fn flight(&self, t: f32, through: bool) -> Vec3 {
        let mut p = self.at(t);
        if t > 0.73 {
            p += self.heading(1.0) * Self::extension(t);
        }
        if through && t < 0.27 {
            p -= self.heading(0.0) * Self::extension(1.0 - t);
        }
        p
    }

    pub fn heading(&self, t: f32) -> Vec3 {
        let s = 1.0 - t;
        ((self.guide - self.door) * (s * s)
            + (self.clear - self.guide) * (2.0 * t * s)
            + (self.exit - self.clear) * (t * t))
            .normalize_or_zero()
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let k = ((x - a) / (b - a)).clamp(0.0, 1.0);
    k * k * (3.0 - 2.0 * k)
}

pub struct PortTraffic<'a> {
    scene: &'a mut Scene,
    local: Mat4,
    seconds: f32,
}

impl<'a> PortTraffic<'a> {
    pub fn new(scene: &'a mut Scene, local: Mat4, seconds: f32) -> Self {
        Self {
            scene,
            local,
            seconds,
        }
    }

    fn fly(
        &mut self,
        hull: &'static str,
        size: f32,
        p: Vec3,
        forward: Vec3,
        roll: f32,
        power: f32,
        turn: f32,
    ) {
        let dir = forward.normalize_or_zero();
        let yaw = dir.x.atan2(dir.z);
        let pitch = -dir.y.clamp(-1.0, 1.0).asin();
        let course = euler_yxz(Vec3::new(pitch, yaw, roll));
        let world = self.local * Mat4::from_translation(p) * course * Mat4::from_scale(Vec3::splat(size));
        let bend = (self.local * course).transform_vector3(Vec3::new(turn, 0.0, 0.0));
        self.scene.actors.push(Actor {
            mesh: hull,
            skin: None,
            world,
            glow: 2.24 + power * 1.34,
            colour: Vec3::ONE,
            casts: size > 1.55,
            surface: None,
            throttle: power,
            bend,
        });
    }

    #[allow(clippy::too_many_arguments)]
    pub fn line(
        &mut self,
        lane: Lane,
        inward: bool,
        period: f32,
        offset: f32,
        count: usize,
        cargo: bool,
        convoy: bool,
        through: bool,
    ) {
        for k in 0..count {
            let mut t = (self.seconds + offset) / period + (k as f32) / (count as f32);
            t -= t.floor();
            if inward {
                t = 1.0 - t;
            }
            let mut phase = t * (0.53 + 0.47 * t * t);
            if inward {
                phase -= 0.063 * smooth(0.19, 0.42, t) * (1.0 - smooth(0.42, 0.74, t));
            }
            let p = lane.flight(phase, through);
            let d = lane.heading(phase);
            let turn = d.cross(lane.heading(phase + 0.06)).y;
            let power = if inward {
                0.15 + 0.35 * t + 0.11 * (t * TAU).cos()
            } else {
                0.25 + 0.68 * smooth(0.08, 0.41, t)
            };
            let roll = (-turn * 2.15).clamp(-0.29, 0.29);
            let (id, size): (&'static str, f32) = if cargo {
                match k % 4 {
                    0 => ("charon", 2.76),
                    1 => ("barge", 1.52),
                    2 => ("obelisk", 1.42),
                    _ => ("caldari", 1.4),
                }
            } else {
                match k % 5 {
                    0 => ("raven", 1.26),
                    1 => ("astero", 0.56),
                    2 => ("barge", 1.05),
                    3 => ("stratios", 0.91),
                    _ => ("escort1", 0.56),
                }
            };
            self.fly(id, size, p, if inward { -d } else { d }, roll, power, turn * 8.0);
            if !convoy || k % 2 != 0 {
                continue;
            }
            for side in [-1.0f32, 1.0f32] {
                let distance = (if side > 0.0 { 4.6 } else { 3.8 }) + 2.25 * smooth(0.3, 0.68, phase);
                let lag = distance * 0.02 / lane.at(phase).distance(lane.at(phase - 0.02)).max(0.01);
                let a = phase - lag;
                let spread = smooth(0.023, 0.156, a);
                let leave = smooth(0.304, 0.52, a);
                let width = side * (0.65 + 1.7 * spread + 11.55 * leave);
                let aim = lane.heading(a);
                let across = Vec3::Y.cross(aim).normalize_or_zero();
                let station = lane.flight(a, through)
                    + across * width
                    + Vec3::Y * (0.33 + (0.86 + side * 0.55) * spread + 4.8 * leave);
                let flare = side
                    * (0.078 * (PI * ((a - 0.021) / 0.14).clamp(0.0, 1.0)).sin()
                        + 0.27 * (PI * ((a - 0.304) / 0.216).clamp(0.0, 1.0)).sin());
                self.fly(
                    "escort1",
                    0.555,
                    station,
                    aim + across * flare + Vec3::Y * flare.abs() * 0.42,
                    roll - flare * 1.87,
                    power + 0.12 + leave * 0.2,
                    turn * 6.0 + flare,
                );
            }
        }
    }

    pub fn patrol(&mut self, from: Vec3, to: Vec3, bend: Vec3, duration: f32, start: f32) {
        let mut t = (self.seconds + start) / duration;
        t -= t.floor();
        let heading = (to - from).normalize_or_zero();
        let right = Vec3::Y.cross(heading).normalize_or_zero();
        let path = Lane::new(
            from,
            from.lerp(to, 0.34) + bend,
            from.lerp(to, 0.66) + bend,
            to,
        );
        for k in 0..3 {
            let f = match k {
                0 => 0.0f32,
                1 => 1.0,
                _ => -1.0,
            };
            let v = t - f.abs() * 0.02;
            let peel = smooth(0.48, 0.9, v);
            let p = path.flight(v, true)
                + right * (f * (4.2 + 42.0 * peel))
                + Vec3::Y * (f * (1.9 + 18.0 * peel));
            let yaw = f * 0.48 * (PI * ((v - 0.48) / 0.42).clamp(0.0, 1.0)).sin();
            let dir = path.heading(v) + right * yaw + Vec3::Y * (yaw * 0.36);
            self.fly(
                if k == 0 { "caldari" } else { "escort1" },
                if k == 0 { 2.27 } else { 1.08 },
                p,
                dir,
                -yaw * 0.93 - 0.07,
                0.73 + 0.29 * peel,
                yaw * 0.87,
            );
        }
    }
}

pub fn traffic_at_jita(s: &mut Scene, clock: f32) {
    let station_world = s
        .actors
        .iter()
        .find(|a| a.mesh == "jita")
        .map(|a| a.world)
        .unwrap_or(Mat4::IDENTITY);
    let local = station_world * Mat4::from_scale(Vec3::splat(1.0 / 84.0));
    let mut port = PortTraffic::new(s, local, clock);
    port.line(Lane::new(Vec3::new(7.3, 12.5, 6.0), Vec3::new(7.3, 12.5, 79.0), Vec3::new(61.0, 28.0, 115.0), Vec3::new(287.0, 64.0, 168.0)), false, 59.0, 60.0, 5, true, true, false);
    port.line(Lane::new(Vec3::new(-8.9, 20.9, 23.0), Vec3::new(-8.9, 20.9, 56.0), Vec3::new(-53.0, 43.0, 91.0), Vec3::new(-289.0, 83.0, 150.0)), false, 37.0, 1.0, 6, false, false, false);
    port.line(Lane::new(Vec3::new(23.5, 15.5, 22.0), Vec3::new(23.5, 15.5, 49.0), Vec3::new(75.0, -2.0, 65.0), Vec3::new(280.0, 4.0, 96.0)), true, 56.0, 15.0, 6, false, false, false);
    port.line(Lane::new(Vec3::new(-34.8, 8.7, 16.0), Vec3::new(-34.8, 8.7, 59.0), Vec3::new(-118.0, 1.0, 83.0), Vec3::new(-283.0, -55.0, 112.0)), true, 54.0, 19.0, 4, true, false, false);
    port.line(Lane::new(Vec3::new(30.6, 14.6, -44.0), Vec3::new(30.6, 14.6, -85.0), Vec3::new(85.0, 24.0, -125.0), Vec3::new(291.0, 89.0, -158.0)), false, 41.0, 9.0, 6, false, false, false);
    port.line(Lane::new(Vec3::new(-25.8, 12.3, -5.0), Vec3::new(-25.8, 12.3, -88.0), Vec3::new(-70.0, 25.0, -117.0), Vec3::new(-275.0, 14.0, -181.0)), true, 42.0, 11.0, 5, false, false, false);
    port.patrol(Vec3::new(-231.0, 33.0, 112.0), Vec3::new(237.0, 52.0, 121.0), Vec3::new(0.0, -25.0, -37.0), 54.0, 5.0);
}

pub fn traffic_at_keep(s: &mut Scene, clock: f32) {
    let station_world = s
        .actors
        .iter()
        .find(|a| a.mesh == "keepstar")
        .map(|a| a.world)
        .unwrap_or(Mat4::IDENTITY);
    let local = station_world * Mat4::from_scale(Vec3::splat(1.0 / 72.0));
    let mut port = PortTraffic::new(s, local, clock);
    port.line(Lane::new(Vec3::new(14.3, -18.8, -23.0), Vec3::new(14.3, -18.8, -65.0), Vec3::new(104.0, -23.0, -99.0), Vec3::new(290.0, 75.0, -123.0)), false, 57.0, 21.0, 5, true, true, false);
    port.line(Lane::new(Vec3::new(-14.3, -18.8, -23.0), Vec3::new(-14.3, -18.8, -56.0), Vec3::new(-63.0, -17.0, -88.0), Vec3::new(-265.0, 74.0, -141.0)), true, 64.0, 25.0, 5, true, false, false);
    port.line(Lane::new(Vec3::new(4.85, -18.8, -23.0), Vec3::new(4.85, -18.8, -67.0), Vec3::new(23.0, 38.0, -142.0), Vec3::new(56.0, 111.0, -296.0)), false, 44.0, 0.0, 6, false, false, false);
    port.line(Lane::new(Vec3::new(-4.9, -18.8, -23.0), Vec3::new(-4.9, -18.8, -61.0), Vec3::new(-33.0, -68.0, -103.0), Vec3::new(-107.0, -166.0, -265.0)), false, 55.0, 6.0, 5, false, false, false);
    port.line(Lane::new(Vec3::new(207.0, 71.0, 257.0), Vec3::new(85.0, 1.0, 85.0), Vec3::new(83.0, 12.0, -85.0), Vec3::new(220.0, 82.0, -247.0)), false, 69.0, 5.0, 6, false, false, true);
    port.line(Lane::new(Vec3::new(-195.0, 7.0, 312.0), Vec3::new(-89.0, 15.0, 102.0), Vec3::new(-78.0, 41.0, -96.0), Vec3::new(-210.0, 8.0, -267.0)), true, 76.0, 21.0, 6, false, false, true);
    port.patrol(Vec3::new(-265.0, 54.0, -104.0), Vec3::new(265.0, 11.0, -114.0), Vec3::new(0.0, -19.0, 37.0), 59.0, 8.0);
}

pub fn traffic_at_yard(s: &mut Scene, seconds: f32) {
    let mut port = PortTraffic::new(s, Mat4::IDENTITY, seconds);
    port.line(Lane::new(Vec3::new(11.72, 1.42, 8.0), Vec3::new(11.72, 1.42, 70.0), Vec3::new(27.0, 45.0, 115.0), Vec3::new(283.0, 121.0, 172.0)), false, 63.0, 7.0, 5, true, true, false);
    port.line(Lane::new(Vec3::new(7.79, 1.42, 6.0), Vec3::new(7.79, 1.42, 73.0), Vec3::new(-35.0, 4.0, 145.0), Vec3::new(-210.0, 10.0, 285.0)), true, 51.0, 21.0, 6, false, false, false);
    port.line(Lane::new(Vec3::new(5.93, -10.31, -29.0), Vec3::new(5.6, -10.31, -68.0), Vec3::new(-36.0, -27.0, -129.0), Vec3::new(-267.0, -64.0, -169.0)), false, 55.0, 9.0, 5, false, false, false);
    port.line(Lane::new(Vec3::new(-187.0, 56.0, -245.0), Vec3::new(-43.0, 37.0, -66.0), Vec3::new(-62.0, 38.0, 74.0), Vec3::new(-206.0, 35.0, 261.0)), false, 69.0, 12.0, 6, false, false, true);
    port.line(Lane::new(Vec3::new(210.0, 46.0, -292.0), Vec3::new(120.0, -15.0, -51.0), Vec3::new(117.0, 21.0, 37.0), Vec3::new(290.0, 42.0, 255.0)), true, 66.0, 23.0, 5, true, false, true);
    port.patrol(Vec3::new(-275.0, 36.0, 108.0), Vec3::new(278.0, 35.0, 114.0), Vec3::new(1.0, -24.0, -14.0), 56.0, 4.0);
}
