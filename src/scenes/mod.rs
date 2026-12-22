pub mod battles;
pub mod capitals;
pub mod patrols;
pub mod shots;
pub mod stations;
pub mod traffic;
pub mod variant;

use glam::{Mat4, Quat, Vec2, Vec3, Vec4};
use std::borrow::Cow;
use std::collections::HashSet;

#[derive(Clone, Copy, Debug)]
pub struct Viewpoint {
    pub eye: Vec3,
    pub target: Vec3,
    pub field: f32,
    pub roll: f32,
}

impl Default for Viewpoint {
    fn default() -> Self {
        Self {
            eye: Vec3::new(0.0, 0.0, 100.0),
            target: Vec3::ZERO,
            field: 40.0,
            roll: 0.0,
        }
    }
}

impl Viewpoint {
    pub fn new(eye: Vec3, target: Vec3, field: f32, roll: f32) -> Self {
        Self {
            eye,
            target,
            field,
            roll,
        }
    }

    #[allow(dead_code)]
    pub fn front(&self) -> Vec3 {
        (self.target - self.eye).normalize_or_zero()
    }

    pub fn view(&self) -> Mat4 {
        // Matches System.Numerics CreateLookAt * CreateRotationZ(roll):
        // in column-vector convention, roll around view Z comes AFTER look_at_rh!
        Mat4::from_rotation_z(self.roll) * Mat4::look_at_rh(self.eye, self.target, Vec3::Y)
    }

    /// Reverse-Z infinite far plane projection.
    pub fn projection(&self, aspect: f32, shift: Vec2) -> Mat4 {
        let half_fov = (self.field * std::f32::consts::PI / 360.0
            * (1.55 / aspect).max(1.0).powf(0.64))
        .min(1.21);
        let cot = 1.0 / half_fov.tan();
        Mat4::from_cols(
            Vec4::new(cot / aspect, 0.0, 0.0, 0.0),
            Vec4::new(0.0, cot, 0.0, 0.0),
            Vec4::new(-shift.x, -shift.y, 0.0, -1.0),
            Vec4::new(0.0, 0.0, 0.12, 0.0),
        )
    }
}

#[derive(Clone, Debug)]
pub struct Actor {
    pub mesh: &'static str,
    pub skin: Option<&'static str>,
    pub world: Mat4,
    pub glow: f32,
    pub colour: Vec3,
    pub casts: bool,
    pub surface: Option<&'static str>,
    pub throttle: f32,
    pub bend: Vec3,
}

impl Actor {
    /// Returns `"mesh"` or `"mesh@skin"` for GPU asset lookup & preloading.
    pub fn asset_key(&self) -> Cow<'static, str> {
        match self.skin {
            Some(skin) if !skin.is_empty() => Cow::Owned(format!("{}@{skin}", self.mesh)),
            _ => Cow::Borrowed(self.mesh),
        }
    }
}

pub const MAX_LOCAL_LIGHTS: usize = 12;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BeamStyle {
    Repair = 0,
    Laser = 1,
    Disintegrator = 2,
    Doomsday = 3,
    Mining = 4,
    WarpPillar = 5,
}

#[derive(Clone, Copy, Debug)]
pub struct Beam {
    pub origin: Vec3,
    pub contact: Vec3,
    pub color: Vec3,
    pub strength: f32,
    pub width: f32,
    pub pulse_speed: f32,
    pub phase: f32,
    pub style: BeamStyle,
}

impl Beam {
    pub fn repair(origin: Vec3, contact: Vec3, strength: f32, phase: f32) -> Self {
        Self {
            origin,
            contact,
            color: Vec3::ONE,
            strength,
            width: 0.094,
            pulse_speed: 0.48,
            phase,
            style: BeamStyle::Repair,
        }
    }
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TracerStyle {
    Ballistic = 0,
    Plasma = 1,
    Missile = 2,
}

#[derive(Clone, Copy, Debug)]
pub struct Tracer {
    pub head: Vec3,
    pub tail: Vec3,
    pub color: Vec3,
    pub width: f32,
    pub intensity: f32,
    pub style: TracerStyle,
}

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstStyle {
    ShieldHit = 0,
    Explosion = 1,
    CynoFlare = 2,
    MuzzleFlash = 3,
}

#[derive(Clone, Copy, Debug)]
pub struct Burst {
    pub position: Vec3,
    pub radius: f32,
    pub color: Vec3,
    pub intensity: f32,
    pub phase: f32,
    pub style: BurstStyle,
}

#[derive(Clone, Copy, Debug)]
pub struct LocalLight {
    pub position: Vec3,
    pub range: f32,
    pub radiance: Vec3,
}

pub struct Scene {
    pub camera: Viewpoint,
    pub sun: Vec3,
    pub sunlight: Vec3,
    pub ambient: Vec3,
    pub bounce: Vec3,
    pub fill_axis: Vec3,
    pub sun_glare: f32,
    pub disc: f32,
    pub exposure: f32,
    pub bloom: f32,
    pub density: f32,
    pub mist: Vec3,
    pub sky: &'static str,
    pub spectral_type: &'static str,
    pub sky_lift: Vec3,
    pub sky_yaw: f32,
    pub sky_tint: Vec3,
    pub stars: f32,
    pub shadow_center: Vec3,
    pub shadow_size: f32,
    pub seconds: f32,
    pub limb: Vec4,
    pub air: Vec3,
    pub actors: Vec<Actor>,
    pub lights: Vec<LocalLight>,
    pub beams: Vec<Beam>,
    pub tracers: Vec<Tracer>,
    pub bursts: Vec<Burst>,
}

impl Default for Scene {
    fn default() -> Self {
        Self {
            camera: Viewpoint::default(),
            sun: Vec3::new(-0.6, 0.5, -0.4),
            sunlight: Vec3::new(6.0, 4.0, 2.8),
            ambient: Vec3::new(0.14, 0.21, 0.35),
            bounce: Vec3::new(0.07, 0.17, 0.31),
            fill_axis: Vec3::new(0.8, -0.3, 0.2),
            sun_glare: 1.0,
            disc: 0.013,
            exposure: 1.0,
            bloom: 0.11,
            density: 0.00032,
            mist: Vec3::new(0.022, 0.045, 0.09),
            sky: "c01",
            spectral_type: "amber",
            sky_lift: Vec3::ZERO,
            sky_yaw: 0.0,
            sky_tint: Vec3::new(0.8, 0.9, 1.0),
            stars: 1.0,
            shadow_center: Vec3::ZERO,
            shadow_size: 130.0,
            seconds: 0.0,
            limb: Vec4::ZERO,
            air: Vec3::ZERO,
            actors: Vec::with_capacity(64),
            lights: Vec::with_capacity(MAX_LOCAL_LIGHTS),
            beams: Vec::with_capacity(8),
            tracers: Vec::new(),
            bursts: Vec::new(),
        }
    }
}

pub fn euler_yxz(rot: Vec3) -> Mat4 {
    Mat4::from_quat(Quat::from_euler(glam::EulerRot::YXZ, rot.y, rot.x, rot.z))
}

impl Scene {
    pub fn add(&mut self, mesh: &'static str, pos: Vec3, size: f32, rot: Vec3, glow: f32) {
        self.add_ex(mesh, pos, Vec3::splat(size), rot, glow, Vec3::ONE, true);
    }

    pub fn add_ex(
        &mut self,
        mesh: &'static str,
        pos: Vec3,
        scale: Vec3,
        rot: Vec3,
        glow: f32,
        tint: Vec3,
        casts: bool,
    ) {
        let world = Mat4::from_translation(pos) * euler_yxz(rot) * Mat4::from_scale(scale);
        self.actors.push(Actor {
            mesh,
            skin: None,
            world,
            glow,
            colour: tint,
            casts,
            surface: None,
            throttle: 0.32,
            bend: Vec3::ZERO,
        });
    }

    pub fn planet(
        &mut self,
        surface: &'static str,
        center: Vec3,
        radius: f32,
        rot: Vec3,
        air: Option<Vec3>,
        tint: Option<Vec3>,
        brightness: f32,
    ) {
        if let Some(a) = air {
            self.limb = Vec4::new(center.x, center.y, center.z, radius);
            self.air = a;
        }
        let world = Mat4::from_translation(center) * euler_yxz(rot) * Mat4::from_scale(Vec3::splat(radius));
        self.actors.push(Actor {
            mesh: "sphere",
            skin: None,
            world,
            glow: brightness,
            colour: tint.unwrap_or(Vec3::ONE),
            casts: false,
            surface: Some(surface),
            throttle: 0.0,
            bend: Vec3::ZERO,
        });
    }

    pub fn light(&mut self, position: Vec3, range: f32, radiance: Vec3) {
        if self.lights.len() < MAX_LOCAL_LIGHTS {
            self.lights.push(LocalLight {
                position,
                range,
                radiance,
            });
        }
    }

    pub fn beam(
        &mut self,
        origin: Vec3,
        contact: Vec3,
        color: Vec3,
        strength: f32,
        width: f32,
        pulse_speed: f32,
        phase: f32,
        style: BeamStyle,
    ) {
        if strength > 0.001 {
            self.beams.push(Beam {
                origin,
                contact,
                color,
                strength,
                width,
                pulse_speed,
                phase,
                style,
            });
        }
    }

    pub fn tracer(
        &mut self,
        head: Vec3,
        tail: Vec3,
        color: Vec3,
        width: f32,
        intensity: f32,
        style: TracerStyle,
    ) {
        if intensity > 0.001 && (head - tail).length_squared() > 1e-4 {
            self.tracers.push(Tracer {
                head,
                tail,
                color,
                width,
                intensity,
                style,
            });
        }
    }

    pub fn burst(
        &mut self,
        position: Vec3,
        radius: f32,
        color: Vec3,
        intensity: f32,
        phase: f32,
        style: BurstStyle,
    ) {
        if intensity > 0.001 && radius > 0.001 {
            self.bursts.push(Burst {
                position,
                radius,
                color,
                intensity,
                phase,
                style,
            });
        }
    }

    pub fn burst_with_light(
        &mut self,
        position: Vec3,
        radius: f32,
        color: Vec3,
        intensity: f32,
        phase: f32,
        style: BurstStyle,
        light_range: f32,
        light_scale: f32,
    ) {
        self.burst(position, radius, color, intensity, phase, style);
        if intensity > 0.01 && light_range > 0.1 {
            self.light(position, light_range, color * (intensity * light_scale));
        }
    }

    pub fn light_space(&self) -> Mat4 {
        let eye = self.shadow_center + self.sun.normalize_or_zero() * self.shadow_size * 2.5;
        let view = Mat4::look_at_rh(eye, self.shadow_center, Vec3::Y);
        let proj = Mat4::orthographic_rh(
            -self.shadow_size,
            self.shadow_size,
            -self.shadow_size,
            self.shadow_size,
            0.1,
            self.shadow_size * 5.0,
        );
        proj * view
    }

    pub fn world_detail(surface: &str) -> Option<&'static str> {
        match surface {
            "terra" => Some("smog"),
            "gas" => Some("storms"),
            "cinder" => Some("magma"),
            "tundra" => Some("frost"),
            "selene" => Some("basalt"),
            _ => None,
        }
    }

    pub fn refl_sky_key(&self) -> String {
        format!("{}_refl", self.sky)
    }

    pub fn required_assets(&self) -> Vec<String> {
        let mut set = HashSet::new();
        set.insert(self.sky.to_string());
        set.insert(self.refl_sky_key());
        for fixed in [
            "stardust",
            "systems",
            "temperatures",
            "guide",
            "lamp",
            "wake",
            "exhaust",
            "faculae",
            "convection",
            "starburst",
            "lens",
            "streak",
            self.spectral_type,
            if matches!(self.spectral_type, "blue" | "white") {
                "cold"
            } else {
                "flare"
            },
        ] {
            set.insert(fixed.to_string());
        }
        if !self.beams.is_empty() {
            set.insert("tether".to_string());
            set.insert("pulse".to_string());
        }
        for a in &self.actors {
            set.insert(a.asset_key().into_owned());
            if matches!(
                a.mesh,
                "jita" | "keepstar" | "fortizar" | "astrahus" | "tatara" | "athanor" | "port1" | "port9" | "as7"
            ) {
                set.insert("projection".to_string());
            }
            if let Some(surf) = a.surface {
                set.insert(surf.to_string());
                if let Some(det) = Self::world_detail(surf) {
                    set.insert(det.to_string());
                }
                if surf == "selene" {
                    set.insert("selene2".to_string());
                    set.insert("polesgrad".to_string());
                    set.insert("baseprint".to_string());
                    set.insert("baselights".to_string());
                }
                if surf == "gas" {
                    set.insert("gasramp".to_string());
                }
                if surf == "terra" {
                    set.insert("ports".to_string());
                }
            }
        }
        set.into_iter().collect()
    }
}

pub struct Shot {
    pub name: &'static str,
    pub region: &'static str,
    pub build: fn(f32) -> Scene,
}

/// Builds scene `idx` at progress `u` (`0..1`) and applies deterministic per-shot randomization
/// when `seed != 0` (EVE SKINs, peer hull swaps, and subtle sky variety).
pub fn build_shot(idx: usize, u: f32, seed: u64) -> Scene {
    let shot_idx = idx % shots::SHOTS.len();
    let mut scene = (shots::SHOTS[shot_idx].build)(u);
    variant::apply_scene_variant(&mut scene, shot_idx, seed);
    scene
}
