use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable};
use glam::{Mat4, Quat, Vec3};
use std::collections::HashMap;

use crate::eve::EveInstall;
use crate::eve::black::{BlackObject, parse_black};
use crate::eve::gr2::parse_gr2;

pub const SOF_ROOT: &str = "res:/dx9/model/spaceobjectfactory/";

/// Maps scene mesh keys to real EVE Online `(hull_name, faction_name)` pairs.
pub fn lookup_hull_spec(key: &str) -> Option<(&'static str, &'static str)> {
    Some(match key {
        // Former Blender fleet ships -> now loaded DIRECTLY from EVE Online's real SOF hulls!
        "ab2" => ("ab2_t1", "amarrbase"),
        "af1" => ("af1_t1", "amarrbase"),
        "as7" => ("as7", "amarrbase"),
        "cc3" => ("cc3_t1", "caldaribase"),
        "gc3" => ("gc3_t1", "gallentebase"),
        "mc1" => ("mc1_t1", "minmatarbase"),
        "tgc" => ("tgc01_t1", "triglavianbase"),
        // Capitals, freighters, stations, citadels, drones
        "port1" => ("cs1", "caldaribase"),
        "port9" => ("cs9", "caldaribase"),
        "tender" => ("oredm1_t1", "orebase"),
        "welder" => ("oredh2_t1", "orebase"),
        "charon" => ("cfr1_t1", "caldaribase"),
        "obelisk" => ("gfr1_t1", "gallentebase"),
        "barge" => ("ci2_t1", "caldaribase"),
        "raven" => ("cb1_t1", "caldaribase"),
        "escort1" => ("cf2_t1", "caldaribase"),
        "jita" => ("jita", "jita44_caldari"),
        "keepstar" => ("cxl1_t1", "upwell"),
        "avatar" => ("at1_t1", "amarrbase"),
        "leviathan" => ("ct1_t1", "caldaribase"),
        "stratios" => ("soec1_t1", "soebase"),
        "astero" => ("soef1_t1", "soebase"),
        "caldari" => ("cbc1_t1", "caldaribase"),
        "machariel" => ("angb1_t1", "angelbase"),
        "thanatos" => ("gca2_t1", "gallentebase"),
        "nyx" => ("gca1_t1", "gallentebase"),
        "vigil" => ("tgb01_t1", "triglavianbase"),
        "ragnarok" => ("mt1_t1", "minmatarbase"),
        // Expanded EVE Online Capitals, Dreadnoughts, Battleships, Pirates, ORE, Stargates & Structures
        "erebus" => ("gt1_t1", "gallentebase"),
        "aeon" => ("aca1_t1", "amarrbase"),
        "wyvern" => ("cca1_t1", "caldaribase"),
        "hel" => ("mca1_t1", "minmatarbase"),
        "archon" => ("aca2_t1", "amarrbase"),
        "chimera" => ("cca2_t1", "caldaribase"),
        "nidhoggur" => ("mca2_t1", "minmatarbase"),
        "azariel" => ("angt1_t1", "angelbase"),
        "revelation" => ("adn1_t1", "amarrbase"),
        "phoenix" => ("cdn1_t1", "caldaribase"),
        "moros" => ("gdn1_t1", "gallentebase"),
        "naglfar" => ("mdn1_t1", "minmatarbase"),
        "zirnitra" => ("tgdn01_t1", "triglavianbase"),
        "sarathiel" => ("angdn1_t1", "angelbase"),
        "drifter_dd" => ("drdn1_t1", "drifter"),
        "apocalypse" => ("ab1_t1", "amarrbase"),
        "armageddon" => ("ab3_t1", "amarrbase"),
        "bhaalgorn" => ("ab3_t1", "bloodraider"),
        "ashimmu" => ("ac2_t1", "bloodraider"),
        "rokh" => ("cb3_t1", "caldaribase"),
        "scorpion" => ("cb2_t1", "caldaribase"),
        "rattlesnake" => ("cb2_t1", "guristas"),
        "gila" => ("cc1_t1", "guristas"),
        "megathron" => ("gb1_t1", "gallentebase"),
        "vindicator" => ("gb1_t1", "serpentis"),
        "vigilant" => ("gc1_t1", "serpentis"),
        "dominix" => ("gb2_t1", "gallentebase"),
        "hyperion" => ("gb3_t1", "gallentebase"),
        "tempest" => ("mb1_t1", "minmatarbase"),
        "typhoon" => ("mb2_t1", "minmatarbase"),
        "maelstrom" => ("mb3_t1", "minmatarbase"),
        "nightmare" => ("sb1_t1", "sanshabase"),
        "barghest" => ("morb1_t1", "mordubase"),
        "orthrus" => ("morc1_t1", "mordubase"),
        "garmur" => ("morf1_t1", "mordubase"),
        "nestor" => ("soeb1_t1", "soebase"),
        "marshal" => ("conb1_t1", "concordbase"),
        "enforcer" => ("conc1_t1", "concordbase"),
        "pacifier" => ("conf1_t1", "concordbase"),
        "cynabal" => ("angc1_t1", "angelbase"),
        "dramiel" => ("angf1_t1", "angelbase"),
        "drekavac" => ("tgbc01_t1", "triglavianbase"),
        "kikimora" => ("tgde01_t1", "triglavianbase"),
        "damavik" => ("tgf01_t1", "triglavianbase"),
        "sleeper_bs" => ("slb1_t1", "sleeperbase"),
        "sleeper_cr" => ("slc1_t1", "sleeperbase"),
        "providence" => ("afr1_t1", "amarrbase"),
        "fenrir" => ("mfr1_t1", "minmatarbase"),
        "rorqual" => ("orecs1_t1", "orebase"),
        "orca" => ("orecs2_t1", "orebase"),
        "hulk" => ("oreba1_t1", "orebase"),
        "venture" => ("oref1_t1", "orebase"),
        "fortizar" => ("cl1_t1", "upwell"),
        "astrahus" => ("cm1_t1", "upwell"),
        "tatara" => ("refl1_t1", "upwell"),
        "athanor" => ("refm1_t1", "upwell"),
        "gate_amarr" => ("astate_gate_large_01a", "amarrbase"),
        "gate_caldari" => ("cstate_gate_large_01a", "caldaribase"),
        "gate_gallente" => ("gstate_gate_large_01a", "gallentebase"),
        "gate_minmatar" => ("mstate_gate_large_01a", "minmatarbase"),
        "gate_trig" => ("tgg2", "triglavianbase"),
        "harbinger" => ("abc1_t1", "amarrbase"),
        "brutix" => ("gbc1_t1", "gallentebase"),
        "hurricane" => ("mbc1_t1", "minmatarbase"),
        "omen" => ("ac1_t1", "amarrbase"),
        "moa" => ("cc1_t1", "caldaribase"),
        "thorax" => ("gc1_t1", "gallentebase"),
        "rupture" => ("mc2_t1", "minmatarbase"),
        "punisher" => ("af2_t1", "amarrbase"),
        "merlin" => ("cf1_t1", "caldaribase"),
        "incursus" => ("gf1_t1", "gallentebase"),
        "rifter" => ("mf1_t1", "minmatarbase"),
        "rock_l" => ("rock_01_l_v1a_brownblue", "asteroidbase"),
        "rock_m" => ("rock_01_m_v1a_whiteyellow", "asteroidbase"),
        "crystal_l" => ("crystal_01_l_v1a_yelloworange", "asteroid_regolith_mercoxit"),
        _ => return None,
    })
}

/// Resolves either a base hull key (`"ab2"`) or a skinned key (`"ab2@sarum"`) into `(hull, faction)`.
pub fn resolve_hull_spec(key: &str) -> Option<(&'static str, &str)> {
    if let Some((base, skin)) = key.split_once('@') {
        let (hull, default_fac) = lookup_hull_spec(base)?;
        let fac = if skin.is_empty() { default_fac } else { skin };
        Some((hull, fac))
    } else {
        lookup_hull_spec(key)
    }
}

/// Maps EVE auxiliary texture/cubemap/mesh keys to their real `res:/` paths inside an EVE install.
pub fn lookup_eve_resource(key: &str) -> Option<&'static str> {
    Some(match key {
        "a01" => "res:/dx9/scene/universe/a01_cube.dds",
        "a02" => "res:/dx9/scene/universe/a02_cube.dds",
        "a03" => "res:/dx9/scene/universe/a03_cube.dds",
        "a04" => "res:/dx9/scene/universe/a04_cube.dds",
        "a05" => "res:/dx9/scene/universe/a05_cube.dds",
        "a07" => "res:/dx9/scene/universe/a07_cube.dds",
        "a10" => "res:/dx9/scene/universe/a10_cube.dds",
        "a13" => "res:/dx9/scene/universe/a13_cube.dds",
        "a15" => "res:/dx9/scene/universe/a15_cube.dds",
        "ah1" => "res:/dx9/scene/universe/ah1_cube.dds",
        "c01" => "res:/dx9/scene/universe/c01_cube.dds",
        "c02" => "res:/dx9/scene/universe/c02_cube.dds",
        "c03" => "res:/dx9/scene/universe/c03_cube.dds",
        "c04" => "res:/dx9/scene/universe/c04_cube.dds",
        "c05" => "res:/dx9/scene/universe/c05_cube.dds",
        "c06" => "res:/dx9/scene/universe/c06_cube.dds",
        "c09" => "res:/dx9/scene/universe/c09_cube.dds",
        "c12" => "res:/dx9/scene/universe/c12_cube.dds",
        "c16" => "res:/dx9/scene/universe/c16_cube.dds",
        "ch1" => "res:/dx9/scene/universe/ch1_cube.dds",
        "g01" => "res:/dx9/scene/universe/g01_cube.dds",
        "g02" => "res:/dx9/scene/universe/g02_cube.dds",
        "g03" => "res:/dx9/scene/universe/g03_cube.dds",
        "g05" => "res:/dx9/scene/universe/g05_cube.dds",
        "g08" => "res:/dx9/scene/universe/g08_cube.dds",
        "g10" => "res:/dx9/scene/universe/g10_cube.dds",
        "gh1" => "res:/dx9/scene/universe/gh1_cube.dds",
        "j01" => "res:/dx9/scene/universe/j01_cube.dds",
        "j02" => "res:/dx9/scene/universe/j02_cube.dds",
        "m01" => "res:/dx9/scene/universe/m01_cube.dds",
        "m03" => "res:/dx9/scene/universe/m03_cube.dds",
        "m06" => "res:/dx9/scene/universe/m06_cube.dds",
        "m09" => "res:/dx9/scene/universe/m09_cube.dds",
        "m12" => "res:/dx9/scene/universe/m12_cube.dds",
        "mh1" => "res:/dx9/scene/universe/mh1_cube.dds",
        "y01" => "res:/dx9/scene/universe/y01_cube.dds",
        // Prefiltered 7-mip GGX reflection cubemaps used by EVE's real PBR shaders!
        "a01_refl" => "res:/dx9/scene/universe/a01_cube_refl.dds",
        "a02_refl" => "res:/dx9/scene/universe/a02_cube_refl.dds",
        "a03_refl" => "res:/dx9/scene/universe/a03_cube_refl.dds",
        "a04_refl" => "res:/dx9/scene/universe/a04_cube_refl.dds",
        "a05_refl" => "res:/dx9/scene/universe/a05_cube_refl.dds",
        "a07_refl" => "res:/dx9/scene/universe/a07_cube_refl.dds",
        "a10_refl" => "res:/dx9/scene/universe/a10_cube_refl.dds",
        "a13_refl" => "res:/dx9/scene/universe/a13_cube_refl.dds",
        "a15_refl" => "res:/dx9/scene/universe/a15_cube_refl.dds",
        "ah1_refl" => "res:/dx9/scene/universe/ah1_cube_refl.dds",
        "c01_refl" => "res:/dx9/scene/universe/c01_cube_refl.dds",
        "c02_refl" => "res:/dx9/scene/universe/c02_cube_refl.dds",
        "c03_refl" => "res:/dx9/scene/universe/c03_cube_refl.dds",
        "c04_refl" => "res:/dx9/scene/universe/c04_cube_refl.dds",
        "c05_refl" => "res:/dx9/scene/universe/c05_cube_refl.dds",
        "c06_refl" => "res:/dx9/scene/universe/c06_cube_refl.dds",
        "c09_refl" => "res:/dx9/scene/universe/c09_cube_refl.dds",
        "c12_refl" => "res:/dx9/scene/universe/c12_cube_refl.dds",
        "c16_refl" => "res:/dx9/scene/universe/c16_cube_refl.dds",
        "ch1_refl" => "res:/dx9/scene/universe/ch1_cube_refl.dds",
        "g01_refl" => "res:/dx9/scene/universe/g01_cube_refl.dds",
        "g02_refl" => "res:/dx9/scene/universe/g02_cube_refl.dds",
        "g03_refl" => "res:/dx9/scene/universe/g03_cube_refl.dds",
        "g05_refl" => "res:/dx9/scene/universe/g05_cube_refl.dds",
        "g08_refl" => "res:/dx9/scene/universe/g08_cube_refl.dds",
        "g10_refl" => "res:/dx9/scene/universe/g10_cube_refl.dds",
        "gh1_refl" => "res:/dx9/scene/universe/gh1_cube_refl.dds",
        "j01_refl" => "res:/dx9/scene/universe/j01_cube_refl.dds",
        "j02_refl" => "res:/dx9/scene/universe/j02_cube_refl.dds",
        "m01_refl" => "res:/dx9/scene/universe/m01_cube_refl.dds",
        "m03_refl" => "res:/dx9/scene/universe/m03_cube_refl.dds",
        "m06_refl" => "res:/dx9/scene/universe/m06_cube_refl.dds",
        "m09_refl" => "res:/dx9/scene/universe/m09_cube_refl.dds",
        "m12_refl" => "res:/dx9/scene/universe/m12_cube_refl.dds",
        "mh1_refl" => "res:/dx9/scene/universe/mh1_cube_refl.dds",
        "y01_refl" => "res:/dx9/scene/universe/y01_cube_refl.dds",
        // Starfield, sun, flares, boosters, repair beams, billboards
        "stardust" => "res:/dx9/scene/starfield/stars01_tile2.dds",
        "systems" => "res:/dx9/scene/starfield/universe_emitter.gr2",
        "temperatures" => "res:/dx9/scene/starfield/starcolors.dds",
        "guide" => "res:/dx9/scene/starfield/staratlas.dds",
        "lamp" => "res:/texture/particle/whitesharp.dds",
        "wake" => "res:/dx9/model/ship/booster/volumetrictrail.gr2",
        "tether" => "res:/texture/fx/beam/beam_wide_01b.dds",
        "pulse" => "res:/texture/fx/gradients/remoterepair_01a.dds",
        "exhaust" => "res:/texture/fx/gradients/trail_mask_02_offset.dds",
        "sphere" => "res:/dx9/model/worldobject/planet/planetsphere.gr2",
        "faculae" => "res:/dx9/model/celestial/sun/sunsurface_01a.dds",
        "convection" => "res:/dx9/model/celestial/sun/sunsurface_01a_mod2b.dds",
        "amber" => "res:/dx9/model/celestial/sun/sunramp_yellow_01a.dds",
        "ember" => "res:/dx9/model/celestial/sun/sunramp_red_01a.dds",
        "blue" => "res:/dx9/model/celestial/sun/sunramp_blue_01a.dds",
        "white" => "res:/dx9/model/celestial/sun/sunramp_white_01a.dds",
        "flare" => "res:/dx9/model/celestial/sun/sunrampcorona_orange_01a.dds",
        "cold" => "res:/dx9/model/celestial/sun/sunrampcorona_blue_01a.dds",
        "starburst" => "res:/texture/flare/thick_streaks.dds",
        "lens" => "res:/texture/flare/flaremainwhiteblur.dds",
        "streak" => "res:/texture/flare/streak_blue.dds",
        "projection" => "res:/texture/advertisement/comboatlas/miniatlas_caldari_01a.dds",
        // EVE Planet maps
        "terra" => "res:/dx9/model/worldobject/planet/terrestrial/terrestrial01_h.dds",
        "smog" => "res:/dx9/model/worldobject/planet/terrestrial/clouddense01_m.dds",
        "ports" => "res:/dx9/model/worldobject/planet/terrestrial/citylight01_g.dds",
        "gas" => "res:/dx9/model/worldobject/planet/gasgiant/gasgiant01_d.dds",
        "storms" => "res:/dx9/model/worldobject/planet/gasgiant/gasgiantdetail01_m.dds",
        "gasramp" => "res:/dx9/model/worldobject/planet/gasgiant/gasgiant01_p.dds",
        "tundra" => "res:/dx9/model/worldobject/planet/ice/ice01_h.dds",
        "frost" => "res:/dx9/model/worldobject/planet/ice/icedetail01_p.dds",
        "cinder" => "res:/dx9/model/worldobject/planet/lava/lava01_h.dds",
        "magma" => "res:/dx9/model/worldobject/planet/lava/lavamagma01_p.dds",
        "selene" => "res:/dx9/model/worldobject/planet/moon/moon01_h.dds",
        "selene2" => "res:/dx9/model/worldobject/planet/moon/moon04_h.dds",
        "basalt" => "res:/dx9/model/worldobject/planet/moon/moondetail02_p.dds",
        "polesgrad" => "res:/dx9/model/worldobject/planet/gradient01_m.dds",
        "baseprint" => "res:/dx9/model/worldobject/planet/moon/decal/moonbase01_a.dds",
        "baselights" => "res:/dx9/model/worldobject/planet/moon/decal/moonbase01_g.dds",
        _ => return None,
    })
}

/// GPU vertex matching EVE Online's real `.sm_hi` V5 vertex shaders (`POSITION0`, `BLENDINDICES0`,
/// `TEXCOORD0`, `TANGENT0`, `TEXCOORD1`) plus geometric `NORMAL0` for depth/shadow/aux passes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct EveVertex {
    pub position: [f32; 3],
    pub blend_indices: [u8; 4],
    pub uv0: [f32; 2],
    pub tangent: [f32; 4],
    pub uv1: [f32; 2],
    pub normal: [f32; 3],
}

/// Per-instance mount transform matching EVE Online's `.sm_hi` `SOIA_ENABLED` instanced shaders
/// (`TEXCOORD8..10` current 3x4 rows, `TEXCOORD11..13` previous 3x4 rows, `TEXCOORD14` id).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct MountInstance {
    pub row0: [f32; 4],
    pub row1: [f32; 4],
    pub row2: [f32; 4],
    pub prev_row0: [f32; 4],
    pub prev_row1: [f32; 4],
    pub prev_row2: [f32; 4],
    pub extra_id: i32,
}

impl MountInstance {
    pub fn from_mat4(m: Mat4) -> Self {
        let r0 = m.row(0).to_array();
        let r1 = m.row(1).to_array();
        let r2 = m.row(2).to_array();
        Self {
            row0: r0,
            row1: r1,
            row2: r2,
            prev_row0: r0,
            prev_row1: r1,
            prev_row2: r2,
            extra_id: 0,
        }
    }
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct BeaconVertex {
    pub pos_size: [f32; 4],
    pub color_phase: [f32; 4],
    pub dir_speed: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct ProjectorVertex {
    pub pos_index: [f32; 4],
    pub right: [f32; 4],
    pub up: [f32; 4],
    pub color: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct DisplaySet {
    pub first: u32,
    pub count: u32,
    pub layer_tex: usize,
    pub mask_tex: usize,
    pub mode: i32,
    pub grid: i32,
}

#[derive(Clone, Debug)]
pub struct ChildFxSection {
    pub start_index: u32,
    pub index_count: u32,
    pub tex_index: usize,
    pub mask_index: Option<usize>,
    pub color: [f32; 4],
    pub uv_xform: [f32; 4], // [scale_u, scale_v, offset_u, offset_v]
    pub additive: bool,
    /// 0 = additive child FX, 1 = alpha-blended billboard/ad, 2 = projected glow decal, 3 = projected shaded albedo/logo decal
    pub mode: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum EveShaderKind {
    QuadV5,
    QuadDetailV5,
    QuadHeatV5,
    QuadHeatDetailV5,
    QuadGlassV5,
    QuadSailsV5,
    QuadInstancedV5,
}

impl EveShaderKind {
    pub fn from_sof_shader(shader: &str, instanced: bool, area_type: &str) -> Self {
        let s = shader.to_ascii_lowercase();
        if instanced || s.contains("quadinstanced") {
            Self::QuadInstancedV5
        } else if s.contains("quadglass") || area_type == "Glass" {
            Self::QuadGlassV5
        } else if s.contains("quadsails") || area_type == "Sails" {
            Self::QuadSailsV5
        } else if s.contains("quadheatdetail") {
            Self::QuadHeatDetailV5
        } else if s.contains("quaddetail") {
            Self::QuadDetailV5
        } else if s.contains("quadheat") {
            Self::QuadHeatV5
        } else {
            Self::QuadV5
        }
    }

    pub fn res_path(self) -> &'static str {
        match self {
            Self::QuadV5 => "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadv5.sm_hi",
            Self::QuadDetailV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quaddetailv5.sm_hi"
            }
            Self::QuadHeatV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadheatv5.sm_hi"
            }
            Self::QuadHeatDetailV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadheatdetailv5.sm_hi"
            }
            Self::QuadGlassV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadglassv5.sm_hi"
            }
            Self::QuadSailsV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadsailsv5.sm_hi"
            }
            Self::QuadInstancedV5 => {
                "res:/graphics/effect.dx11/managed/space/spaceobject/v5/quad/quadinstancedv5.sm_hi"
            }
        }
    }
}

#[derive(Clone, Debug)]
pub struct SofSection {
    pub start_index: u32,
    pub index_count: u32,
    pub first_instance: u32,
    pub instance_count: u32,
    pub instanced: bool,
    pub shader_kind: EveShaderKind,
    /// Texture indices into `SofHullData::textures` keyed by EVE shader texture name (e.g. "AlbedoMap")
    pub texture_slots: HashMap<String, usize>,
    /// Named vec4 parameters for EVE's real `CB0` (`Mtl1DiffuseColor`, `Mtl1FresnelColor`, `Mtl1Gloss`,
    /// `Mtl1DustDiffuseColor`, `GeneralGlowColor`, `GeneralData`, `Detail1Data`, `DetailSelector`, ...)
    pub params: HashMap<String, [f32; 4]>,
    pub glow_scale: f32,
}

#[derive(Clone, Debug)]
pub struct SofTextureRef {
    pub res_path: String,
    pub srgb: bool,
}

/// Complete CPU-side EVE Online hull built directly from `E:\EVE` `.black` + `.gr2` files.
pub struct SofHullData {
    pub vertices: Vec<EveVertex>,
    pub indices: Vec<u32>,
    pub mounts: Vec<MountInstance>,
    pub sections: Vec<SofSection>,
    pub beacons: Vec<BeaconVertex>,
    pub thruster_count: u32,
    pub projectors: Vec<ProjectorVertex>,
    pub displays: Vec<DisplaySet>,
    pub child_fx: Vec<ChildFxSection>,
    pub textures: Vec<SofTextureRef>,
}

struct MaterialCache<'a> {
    install: &'a EveInstall,
    mats: HashMap<String, BlackObject>,
}

impl<'a> MaterialCache<'a> {
    fn new(install: &'a EveInstall) -> Self {
        Self {
            install,
            mats: HashMap::new(),
        }
    }

    fn get(&mut self, mat_name: &str) -> Option<&BlackObject> {
        if mat_name.is_empty() {
            return None;
        }
        if !self.mats.contains_key(mat_name) {
            let path = format!("{SOF_ROOT}materials/{mat_name}.black");
            if let Ok(bytes) = self.install.read_bytes(&path) {
                if let Ok(obj) = parse_black(&bytes) {
                    self.mats.insert(mat_name.to_string(), obj);
                }
            }
        }
        self.mats.get(mat_name)
    }
}

fn find_param(obj: &BlackObject, name: &str) -> Option<[f32; 4]> {
    for p in obj.get_obj_array("parameters") {
        if p.get_str("name") == name {
            return p.get_vec4("value");
        }
    }
    None
}

/// Exact Carbon `EveSOFDataFactionColorSet` lookup: unset color slots default to `(0, 0, 0)` (invisible),
/// which is how base factions keep SKIN-only `PrimaryBanner` / `PrimaryFx` / `SecondaryFx` sets hidden!
fn faction_color(color_set: Option<&BlackObject>, name: &str) -> Vec3 {
    color_set
        .and_then(|cs| cs.get_vec4(name))
        .map(|v| Vec3::new(v[0], v[1], v[2]))
        .unwrap_or(Vec3::ZERO)
}

fn faction_light(color_set: Option<&BlackObject>, name: &str) -> Vec3 {
    let c = faction_color(color_set, name);
    if c.length_squared() > 1e-6 {
        c
    } else {
        Vec3::new(0.45, 0.64, 1.0)
    }
}

fn color_type_name(ct: i32) -> &'static str {
    // Exact `ColorType` enum from CCP Carbon/Trinity (`EveSOFData.h:177` / `trinityEnums.js`)
    match ct {
        0 => "Primary",
        1 => "Secondary",
        2 => "Tertiary",
        3 => "Black",
        4 => "White",
        5 => "Yellow",
        6 => "Orange",
        7 => "Red",
        8 => "Blue",
        9 => "Green",
        10 => "Cyan",
        11 => "Fire",
        12 => "Hull",
        13 => "Glass",
        14 => "Reactor",
        15 => "Darkhull",
        16 => "Booster",
        17 => "Killmark",
        18 => "PrimaryLight",
        19 => "SecondaryLight",
        20 => "TertiaryLight",
        21 => "WhiteLight",
        22 => "PrimaryHologram",
        23 => "SecondaryHologram",
        24 => "TertiaryHologram",
        25 => "State0",
        26 => "State1",
        27 => "State2",
        28 => "State3",
        29 => "StateVulnerable",
        30 => "StateInvulnerable",
        31 => "PrimaryForcefield",
        32 => "SecondaryForcefield",
        33 => "PrimaryBanner",
        34 => "PrimaryFx",
        35 => "SecondaryFx",
        36 => "PrimarySpotlight",
        37 => "SecondarySpotlight",
        38 => "TertiarySpotlight",
        39 => "PrimaryBillboard",
        _ => "PrimaryLight",
    }
}

/// Exact Carbon `EveSOFDNA::ModifyTextureResPath`: tries faction-specific `<dir>/<insert>/<stem>_<insert>_<suffix>` first!
fn modify_texture_res_path(install: &EveInstall, path: &str, res_path_insert: &str) -> String {
    if res_path_insert.is_empty() || path.is_empty() {
        return path.to_string();
    }
    let norm = path.replace('\\', "/");
    let with_folder = if let Some(slash) = norm.rfind('/') {
        format!("{}/{}/{}", &norm[..slash], res_path_insert, &norm[slash + 1..])
    } else {
        norm.clone()
    };
    if let Some(last_slash) = with_folder.rfind('/') {
        let dir = &with_folder[..=last_slash];
        let fname = &with_folder[last_slash + 1..];
        if let Some(us) = fname.rfind('_') {
            let candidate = format!("{dir}{}_{res_path_insert}{}", &fname[..us], &fname[us..]);
            if install.exists(&candidate) {
                return candidate;
            }
        }
    }
    path.to_string()
}

/// Builds a complete `SofHullData` directly from an EVE Online installation!
pub fn build_sof_hull(install: &EveInstall, hull_name: &str, faction_name: &str) -> Result<SofHullData> {
    let hull_path = format!("{SOF_ROOT}hulls/{hull_name}.black");
    let faction_path = format!("{SOF_ROOT}factions/{faction_name}.black");

    let hull_obj = parse_black(&install.read_bytes(&hull_path)?)
        .with_context(|| format!("Parsing hull {hull_path}"))?;
    let faction_obj = parse_black(&install.read_bytes(&faction_path)?)
        .with_context(|| format!("Parsing faction {faction_path}"))?;

    let area_types = faction_obj.get_obj("areaTypes");
    let color_set = faction_obj.get_obj("colorSet");
    let logo_set = faction_obj.get_obj("logoSet");
    let res_path_insert = faction_obj.get_str("resPathInsert");
    let is_sof6 = hull_obj.get_bool("sof6", false);
    let is_station = hull_obj.get_str("category") == "station"
        || matches!(hull_name, "jita" | "cxl1_t1" | "as7" | "cs1" | "cs9");

    // Exact Carbon visibility group filtering (`faction.visibilityGroupSet.visibilityGroups`)
    // Always allow empty `""` and `"primary"`; reject SKIN/event-only sets like `blackfriday_2023`!
    let mut allowed_vis: std::collections::HashSet<String> = std::collections::HashSet::new();
    allowed_vis.insert(String::new());
    allowed_vis.insert("primary".to_string());
    if let Some(vgs) = faction_obj.get_obj("visibilityGroupSet") {
        for gs in vgs.get_obj_array("visibilityGroups") {
            let s = gs.get_str("str").to_ascii_lowercase();
            if !s.is_empty() {
                allowed_vis.insert(s);
            }
        }
    }
    let is_vis_allowed = |vg: &str| -> bool {
        vg.is_empty() || allowed_vis.contains(&vg.to_ascii_lowercase())
    };

    // Faction child visibility overrides (`faction.children[groupIndex].isVisible`,
    // exact Carbon default in `EveSOFDataFactionChild.js:34` is `false`!)
    let mut faction_child_visible: HashMap<i32, bool> = HashMap::new();
    for fc in faction_obj.get_obj_array("children") {
        let gi = fc.get_i32("groupIndex", -1);
        if gi >= 0 {
            faction_child_visible.insert(gi, fc.get_bool("isVisible", false));
        }
    }

    // Build faction planeSet & spotlightSet lookup tables by `groupIndex` (per `EveSOF.js`)
    let mut faction_plane_colors: HashMap<i32, [f32; 4]> = HashMap::new();
    for fp in faction_obj.get_obj_array("planeSets") {
        let gi = fp.get_i32("groupIndex", -1);
        if gi >= 0 {
            if let Some(c) = fp.get_vec4("color") {
                faction_plane_colors.insert(gi, c);
            }
        }
    }
    let mut faction_spotlights: HashMap<i32, ([f32; 4], [f32; 4], [f32; 4])> = HashMap::new();
    for fs in faction_obj.get_obj_array("spotlightSets") {
        let gi = fs.get_i32("groupIndex", -1);
        if gi >= 0 {
            let cc = fs.get_vec4("coneColor").unwrap_or([0.45, 0.72, 1.0, 1.0]);
            let fc = fs.get_vec4("flareColor").unwrap_or(cc);
            let sc = fs.get_vec4("spriteColor").unwrap_or(cc);
            faction_spotlights.insert(gi, (cc, fc, sc));
        }
    }

    let mut mat_cache = MaterialCache::new(install);
    let mut textures: Vec<SofTextureRef> = Vec::new();
    let mut tex_map: HashMap<(String, bool), usize> = HashMap::new();

    let mut add_tex = |res_path: &str, srgb: bool| -> Option<usize> {
        if res_path.is_empty() || !install.exists(res_path) {
            return None;
        }
        let norm = EveInstall::normalize_res_path(res_path);
        let key = (norm.clone(), srgb);
        if let Some(&idx) = tex_map.get(&key) {
            return Some(idx);
        }
        let idx = textures.len();
        textures.push(SofTextureRef {
            res_path: norm,
            srgb,
        });
        tex_map.insert(key, idx);
        Some(idx)
    };

    let mut vertices: Vec<EveVertex> = Vec::new();
    let mut indices: Vec<u32> = Vec::new();
    let mut mounts: Vec<MountInstance> = vec![MountInstance::from_mat4(Mat4::IDENTITY)];
    let mut sections: Vec<SofSection> = Vec::new();
    let center: Vec3;
    let scale: f32;

    // Collect hull areas (opaque + decal + transparent)
    let mut all_areas: Vec<&BlackObject> = Vec::new();
    all_areas.extend(hull_obj.get_obj_array("opaqueAreas"));
    all_areas.extend(hull_obj.get_obj_array("decalAreas"));
    all_areas.extend(hull_obj.get_obj_array("transparentAreas"));

    // Helper closure to build material params & texture bindings for one area
    let mut describe_area = |area: &BlackObject,
                             start: u32,
                             count: u32,
                             first_inst: u32,
                             inst_count: u32,
                             instanced: bool|
     -> SofSection {
        let area_name = area.get_str("name");
        // Exact `EveSOFDataArea::AreaType` enum from CCP Carbon (`EveSOFDataArea.js`)
        let area_type_str = match area.get_i32("areaType", 0) {
            1 => "Glass",
            2 => "Sails",
            3 => "Reactor",
            4 => "Darkhull",
            6 => "Rock",
            7 => "Monument",
            8 => "Ornament",
            9 => "SimplePrimary",
            10 => "Turret",
            _ => {
                if area_name.to_ascii_lowercase().contains("ornament") {
                    "Ornament"
                } else {
                    "Primary"
                }
            }
        };

        let shader_kind =
            EveShaderKind::from_sof_shader(area.get_str("shader"), instanced, area_type_str);

        let mut params: HashMap<String, [f32; 4]> = HashMap::new();
        params.insert("GeneralData".into(), [1.0, 0.0, 0.0, 0.0]); // PaintMapInfluence = 1.0

        // Load all 4 zone materials & exact glow colorType from the faction's `areaTypes`!
        let zone_obj = area_types
            .and_then(|at| at.get_obj(area_type_str).or_else(|| at.get_obj("Primary")));
        let primary_obj = area_types.and_then(|at| at.get_obj("Primary"));

        // Resolve exact area glow color from `areaTypes.<Zone>.colorType` (per `EveSOFDataAreaMaterial.js:88`,
        // Carbon defaults `colorType` to `12` = `TYPE_HULL`, which is the faction's warm window/deck light color!)
        let default_glow_ct = match area_type_str {
            "Reactor" => 14, // Reactor
            "Glass" => 13,   // Glass
            "Darkhull" => 15,
            _ => 12,         // Hull (exact Carbon default!)
        };
        let glow_ct = zone_obj
            .map(|z| z.get_i32("colorType", default_glow_ct))
            .unwrap_or(default_glow_ct);
        let mut glow_rgb = faction_light(color_set, color_type_name(glow_ct));
        if glow_rgb.length_squared() < 0.04 {
            glow_rgb = faction_light(color_set, "Hull");
        }
        if glow_rgb.length_squared() < 0.04 {
            glow_rgb = faction_light(color_set, "PrimaryLight");
        }
        params.insert(
            "GeneralGlowColor".into(),
            [glow_rgb.x, glow_rgb.y, glow_rgb.z, 1.0],
        );

        for m_idx in 1..=4 {
            let mkey = format!("material{m_idx}");
            let mut mat_id = zone_obj.map(|z| z.get_str(&mkey)).unwrap_or("");
            if mat_id.is_empty() {
                mat_id = primary_obj.map(|z| z.get_str(&mkey)).unwrap_or("");
            }
            let (mut diff, mut dust, mut fres, mut gloss) = (
                [0.075, 0.09, 0.135, 1.0],
                [0.04, 0.04, 0.04, 1.0],
                [0.07, 0.075, 0.08, 1.0],
                [0.5, 0.0, 0.0, 0.0],
            );
            if let Some(m_obj) = mat_cache.get(mat_id) {
                if let Some(v) = find_param(m_obj, "DiffuseColor") {
                    diff = v;
                }
                if let Some(v) = find_param(m_obj, "DustDiffuseColor") {
                    dust = v;
                }
                if let Some(v) = find_param(m_obj, "FresnelColor") {
                    fres = v;
                }
                if let Some(v) = find_param(m_obj, "Gloss") {
                    gloss = v;
                }
            }
            // Jita crate underside livery adjustment
            if hull_name == "jita" && m_idx == 4 && diff[0] > 0.7 {
                diff = [0.045, 0.062, 0.081, 1.0];
            }
            params.insert(format!("Mtl{m_idx}DiffuseColor"), diff);
            params.insert(format!("Mtl{m_idx}DustDiffuseColor"), dust);
            params.insert(format!("Mtl{m_idx}FresnelColor"), fres);
            params.insert(format!("Mtl{m_idx}Gloss"), gloss);
            params.insert(format!("Mtl{m_idx}HeatGlowData"), [0.0, 0.0, 0.0, 0.0]);
        }

        // Copy all area-authored parameters (Detail1Data, Detail2Data, Detail3Data, DetailSelector, etc.)
        for p in area.get_obj_array("parameters") {
            let pname = p.get_str("name");
            if let Some(val) = p.get_vec4("value") {
                params.insert(pname.to_string(), val);
            }
        }
        params
            .entry("DetailSelector".into())
            .or_insert([0.0, 0.0, 0.0, 0.0]);
        params
            .entry("DetailAlbedoColor".into())
            .or_insert([0.1, 0.1, 0.1, 1.0]);
        params
            .entry("DetailFresnelColor".into())
            .or_insert([0.04, 0.04, 0.04, 1.0]);

        // Bind all textures declared by the area (with faction `resPathInsert` resolution!)
        let mut texture_slots = HashMap::new();
        for t in area.get_obj_array("textures") {
            let tname = t.get_str("name");
            let tpath = modify_texture_res_path(install, t.get_str("resFilePath"), res_path_insert);
            let is_srgb = matches!(tname, "AlbedoMap" | "DirtMap");
            if let Some(tid) = add_tex(&tpath, is_srgb) {
                texture_slots.insert(tname.to_string(), tid);
            }
        }

        let glow_scale = if area_name.to_ascii_lowercase().contains("booster") {
            2.2
        } else if area_type_str == "Glass" {
            1.35
        } else {
            1.0
        };

        SofSection {
            start_index: start,
            index_count: count,
            first_instance: first_inst,
            instance_count: inst_count,
            instanced,
            shader_kind,
            texture_slots,
            params,
            glow_scale,
        }
    };

    // 1. Load main hull geometry (.gr2)
    let main_geo_path = hull_obj.get_str("geometryResFilePath");
    let main_mesh = parse_gr2(&install.read_bytes(main_geo_path)?)
        .with_context(|| format!("Parsing main GR2 {main_geo_path}"))?;

    // Compute normalization center and scale for scene coordinates
    let mut bmin = Vec3::splat(f32::MAX);
    let mut bmax = Vec3::splat(f32::MIN);
    for &p in &main_mesh.positions {
        let v = Vec3::from(p);
        bmin = bmin.min(v);
        bmax = bmax.max(v);
    }
    center = (bmin + bmax) * 0.5;
    let half_ext = (bmax - bmin) * 0.5;
    scale = half_ext.x.max(half_ext.y).max(half_ext.z).max(1e-4);

    let main_v_offset = vertices.len() as u32;
    for i in 0..main_mesh.positions.len() {
        let p = (Vec3::from(main_mesh.positions[i]) - center) / scale;
        vertices.push(EveVertex {
            position: p.to_array(),
            blend_indices: [0, 0, 0, 0],
            uv0: main_mesh.uv0[i],
            tangent: main_mesh.tangents[i],
            uv1: main_mesh.uv1[i],
            normal: main_mesh.normals[i],
        });
    }

    for (slot_idx, &(g_start, g_count, _mat_idx)) in main_mesh.groups.iter().enumerate() {
        let start = indices.len() as u32;
        let end = (g_start + g_count).min(main_mesh.indices.len() as u32);
        for k in g_start..end {
            let idx = main_mesh.indices[k as usize];
            if (idx as usize) < main_mesh.positions.len() {
                indices.push(main_v_offset + idx);
            }
        }
        let count = indices.len() as u32 - start;
        if count > 0 {
            // Exact Carbon `EveSOFDataHullArea`: `index` defaults to 0, `count` defaults to 1!
            let area = all_areas
                .iter()
                .copied()
                .find(|a| {
                    let idx = a.get_i32("index", 0);
                    let cnt = a.get_i32("count", 1).max(1);
                    (slot_idx as i32) >= idx && (slot_idx as i32) < idx + cnt
                })
                .or_else(|| all_areas.first().copied());
            if let Some(area) = area {
                sections.push(describe_area(area, start, count, 0, 1, false));
            }
        }
    }

    // 2. Load instanced meshes (crates, docking bays, turrets, station modules!)
    for inst_obj in hull_obj.get_obj_array("instancedMeshes") {
        let geo_path = inst_obj.get_str("geometryResPath");
        let raw_instances = inst_obj.get_instances("instances");
        if geo_path.is_empty() || raw_instances.is_empty() {
            continue;
        }
        let Ok(gr2_bytes) = install.read_bytes(geo_path) else {
            continue;
        };
        let Ok(inst_mesh) = parse_gr2(&gr2_bytes) else {
            continue;
        };

        let first_inst = mounts.len() as u32;
        for row in raw_instances {
            let q = Quat::from_xyzw(row[0], row[1], row[2], row[3]).normalize();
            let s = Vec3::new(row[4], row[5], row[6]);
            let pos = (Vec3::new(row[7], row[8], row[9]) - center) / scale;
            // Notice: instanced mesh vertices are divided by `scale`, while translation is `(pos - center)/scale`!
            let m = Mat4::from_scale_rotation_translation(s, q, pos);
            mounts.push(MountInstance::from_mat4(m));
        }
        let inst_count = mounts.len() as u32 - first_inst;
        if inst_count == 0 {
            continue;
        }

        let v_offset = vertices.len() as u32;
        for i in 0..inst_mesh.positions.len() {
            let p = Vec3::from(inst_mesh.positions[i]) / scale;
            vertices.push(EveVertex {
                position: p.to_array(),
                blend_indices: [0, 0, 0, 0],
                uv0: inst_mesh.uv0[i],
                tangent: inst_mesh.tangents[i],
                uv1: inst_mesh.uv1[i],
                normal: inst_mesh.normals[i],
            });
        }

        let start = indices.len() as u32;
        for &idx in &inst_mesh.indices {
            if (idx as usize) < inst_mesh.positions.len() {
                indices.push(v_offset + idx);
            }
        }
        let count = indices.len() as u32 - start;
        if count > 0 {
            sections.push(describe_area(inst_obj, start, count, first_inst, inst_count, true));
        }
    }

    // 3. Lights: spriteSets, spotlightSets (+ volumetric cones!), hazeSets, spriteLineSets, lightSets,
    //    planeSets, banners/bannerSets (for BOTH ships and stations!), and boosters (last!)
    let mut beacons: Vec<BeaconVertex> = Vec::new();
    let mut projectors: Vec<ProjectorVertex> = Vec::new();
    let mut displays: Vec<DisplaySet> = Vec::new();

    for set in hull_obj.get_obj_array("spriteSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        for item in set.get_obj_array("items") {
            let Some(pos) = item.get_vec3("position") else {
                continue;
            };
            let p = (Vec3::from(pos) - center) / scale;
            let rate = item.get_f32("blinkRate", 0.0);
            let raw_size = item.get_f32("maxScale", 2.0);
            let phase = item.get_f32("blinkPhase", 0.0);
            let intensity = item.get_f32("intensity", 1.0).clamp(0.15, 4.0);
            let ct = item.get_i32("colorType", 18); // default PrimaryLight
            let tint = faction_color(color_set, color_type_name(ct)) * intensity;
            if tint.length_squared() < 1e-5 {
                continue;
            }
            let size = if is_station {
                (0.00085 * raw_size).clamp(0.0009, 0.0055)
            } else {
                (raw_size / scale * 0.36).clamp(0.0018, 0.015)
            };
            beacons.push(BeaconVertex {
                pos_size: [p.x, p.y, p.z, size],
                color_phase: [tint.x, tint.y, tint.z, phase],
                dir_speed: [0.0, 0.0, 0.0, rate],
            });
        }
    }

    for set in hull_obj.get_obj_array("spotlightSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        let cone_tex = add_tex(set.get_str("coneTextureResPath"), false)
            .or_else(|| add_tex("res:/texture/sprite/spotlight4.dds", false));
        let cone_first = projectors.len() as u32;
        for item in set.get_obj_array("items") {
            let Some(m) = item.get_mat4("transform") else {
                continue;
            };
            let pos = (Vec3::new(m[3][0], m[3][1], m[3][2]) - center) / scale;
            let sx = Vec3::new(m[0][0], m[0][1], m[0][2]) / scale;
            let sy = Vec3::new(m[1][0], m[1][1], m[1][2]) / scale;
            let sz = Vec3::new(m[2][0], m[2][1], m[2][2]) / scale;
            let cone_i = item.get_f32("coneIntensity", 0.6).clamp(0.0, 3.0);
            let flare_i = item.get_f32("flareIntensity", 1.0).clamp(0.1, 3.0);

            let (cone_col, flare_col) = if is_sof6 {
                let base = faction_color(color_set, color_type_name(item.get_i32("colorType", 36)));
                (base * cone_i, base * flare_i)
            } else if let Some(&(cc, fc, _sc)) =
                faction_spotlights.get(&item.get_i32("groupIndex", -1))
            {
                (
                    Vec3::new(cc[0], cc[1], cc[2]) * cone_i,
                    Vec3::new(fc[0], fc[1], fc[2]) * flare_i,
                )
            } else {
                let base = faction_color(color_set, "PrimarySpotlight");
                (base * cone_i, base * flare_i)
            };
            if flare_col.length_squared() + cone_col.length_squared() < 1e-5 {
                continue;
            }

            let flare_size = (sx.length().max(sy.length()) * 0.75).clamp(0.0018, 0.014);
            beacons.push(BeaconVertex {
                pos_size: [pos.x, pos.y, pos.z, flare_size],
                color_phase: [flare_col.x, flare_col.y, flare_col.z, 0.0],
                dir_speed: [0.0; 4],
            });

            // Crossed volumetric spotlight cone quads (matching EVE's `EveSpotlightSet` cone beams!)
            if cone_tex.is_some() && cone_i > 0.02 && sz.length() > 0.003 {
                let mid = pos + sz * 0.5;
                projectors.push(ProjectorVertex {
                    pos_index: [mid.x, mid.y, mid.z, 0.0],
                    right: [sx.x, sx.y, sx.z, 0.0],
                    up: [-sz.x, -sz.y, -sz.z, 0.0],
                    color: [cone_col.x, cone_col.y, cone_col.z, 0.0],
                });
                projectors.push(ProjectorVertex {
                    pos_index: [mid.x, mid.y, mid.z, 0.0],
                    right: [sy.x, sy.y, sy.z, 0.0],
                    up: [-sz.x, -sz.y, -sz.z, 0.0],
                    color: [cone_col.x, cone_col.y, cone_col.z, 0.0],
                });
            }
        }
        if let Some(ctex) = cone_tex {
            if projectors.len() as u32 > cone_first {
                displays.push(DisplaySet {
                    first: cone_first,
                    count: projectors.len() as u32 - cone_first,
                    layer_tex: ctex,
                    mask_tex: ctex,
                    mode: 5, // Volumetric spotlight cone!
                    grid: 1,
                });
            }
        }
    }

    // Volumetric Haze Sets (`hazeSets` — glowing halos around docking bays, engines, towers!)
    for set in hull_obj.get_obj_array("hazeSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        for item in set.get_obj_array("items") {
            let Some(pos) = item.get_vec3("position") else {
                continue;
            };
            let p = (Vec3::from(pos) - center) / scale;
            let scl = item.get_vec3("scaling").map(Vec3::from).unwrap_or(Vec3::ONE);
            let rad = (scl.max_element() / scale * 0.25).clamp(0.004, 0.045);
            let bright = item.get_f32("hazeBrightness", 0.5).clamp(0.05, 1.5);
            let ct = item.get_i32("colorType", 18);
            let tint = faction_color(color_set, color_type_name(ct)) * (bright * 0.45);
            if tint.length_squared() < 1e-5 {
                continue;
            }
            beacons.push(BeaconVertex {
                pos_size: [p.x, p.y, p.z, rad],
                color_phase: [tint.x, tint.y, tint.z, 0.0],
                dir_speed: [0.0; 4],
            });
        }
    }

    // PlaneSets (holograms, shields, docking bay glows, windows, billboards) for ALL hulls!
    let fallback_white_tex = add_tex("res:/texture/sprite/white2.dds", false)
        .or_else(|| add_tex("res:/texture/sprite/softwhite.dds", false))
        .unwrap_or(0);
    for set in hull_obj.get_obj_array("planeSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        let first = projectors.len() as u32;
        let usage = set.get_i32("usage", 0);
        let name = set.get_str("name");
        // Don't skip planesets if layer1 or mask is empty — fall back cleanly (especially for Billboards)!
        let layer_tex = add_tex(set.get_str("layer1MapResPath"), false).unwrap_or(fallback_white_tex);
        let mask_tex = add_tex(set.get_str("maskMapResPath"), false).unwrap_or(fallback_white_tex);
        let grid = set.get_i32("atlasSize", 1).max(1);
        let low_name = name.to_ascii_lowercase();
        let mode = if usage == 2 || usage == 3 || low_name.contains("billboard") {
            3 // Real EVE Corporate Billboard!
        } else if usage == 5 || low_name.contains("haze") || low_name.contains("edges") {
            2 // Volumetric haze/edge glow!
        } else if low_name.contains("shield") || low_name.contains("forcefield") {
            1 // Docking forcefield!
        } else if low_name.contains("window") {
            4 // Illuminated window rows!
        } else {
            0 // Station / ship holograms & sprite panels!
        };
        for item in set.get_obj_array("items") {
            let Some(pos) = item.get_vec3("position") else {
                continue;
            };
            let Some(scl) = item.get_vec3("scaling") else {
                continue;
            };
            let q = item
                .get_vec4("rotation")
                .map(|r| {
                    let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                    if q.length_squared() > 0.001 {
                        q.normalize()
                    } else {
                        Quat::IDENTITY
                    }
                })
                .unwrap_or(Quat::IDENTITY);
            let idx = item.get_i32("maskMapAtlasIndex", 0).clamp(0, grid * grid - 1);
            let p = (Vec3::from(pos) - center) / scale;
            let sz = Vec3::from(scl) / scale;

            // Exact Carbon `SetupPlaneSets` color resolution (SOF6 colorType * intensity vs legacy faction planeSet!)
            // Unset faction color slots (e.g. `PrimaryBanner` on base factions) evaluate to (0,0,0) and stay hidden!
            let mut col = if is_sof6 {
                let ct = item.get_i32("colorType", 22); // PrimaryHologram
                let base = faction_color(color_set, color_type_name(ct));
                let inten = item.get_f32("intensity", 1.0).clamp(0.05, 4.0);
                [base.x * inten, base.y * inten, base.z * inten, 1.0]
            } else {
                let gi = item.get_i32("groupIndex", -1);
                if let Some(&fc) = faction_plane_colors.get(&gi) {
                    fc
                } else if gi >= 0 {
                    // Legacy planeSet with explicit groupIndex not enabled in faction.planeSets -> hidden!
                    [0.0, 0.0, 0.0, 0.0]
                } else {
                    item.get_vec4("color").unwrap_or([0.0, 0.0, 0.0, 0.0])
                }
            };
            if col[0] + col[1] + col[2] < 0.001 {
                continue;
            }
            // Keep overlapping station holograms crisp and saturated without blowing out to solid white
            let cmax = col[0].max(col[1]).max(col[2]);
            if cmax > 1.25 {
                let s = 1.25 / cmax;
                col[0] *= s;
                col[1] *= s;
                col[2] *= s;
            }
            let x = q * (Vec3::X * sz.x);
            let y = q * (Vec3::Y * sz.y);
            let seed = ((projectors.len() * 137) % 512) as f32;
            projectors.push(ProjectorVertex {
                pos_index: [p.x, p.y, p.z, idx as f32],
                right: [x.x, x.y, x.z, 0.0],
                up: [y.x, y.y, y.z, 0.0],
                color: [col[0], col[1], col[2], seed],
            });
        }
        if projectors.len() as u32 > first {
            displays.push(DisplaySet {
                first,
                count: projectors.len() as u32 - first,
                layer_tex,
                mask_tex,
                mode,
                grid,
            });
        }
    }

    // Load EVE runtime child FX `.black` trees (e.g. Jita 4-4's `jita_fx_01a.black` containing
    // the giant 3D `Jita 4-4` emblem, superwide/square/tall corporate billboards, pulsing windows,
    // 3D holographic projectors, and station light sources!) + Hull `decalSets`!
    let mut child_fx: Vec<ChildFxSection> = Vec::new();
    let mut loaded_child_meshes: HashMap<String, crate::eve::gr2::Gr2Mesh> = HashMap::new();
    for ch in hull_obj.get_obj_array("children") {
        // Exact Carbon rule: children with `groupIndex >= 0` are SKIN/faction-gated and ONLY appear
        // when `faction.children` explicitly enables that `groupIndex` with `isVisible == true`!
        let gi = ch.get_i32("groupIndex", -1);
        if gi >= 0 && faction_child_visible.get(&gi) != Some(&true) {
            continue;
        }
        if !ch.get_bool("isVisible", true) || !is_vis_allowed(ch.get_str("visibilityGroup")) {
            continue;
        }
        let rpath = ch.get_str("redFilePath");
        let low_r = rpath.to_ascii_lowercase();
        if rpath.is_empty()
            || low_r.contains("audio")
            || low_r.contains("controller")
            || low_r.contains("shipdefense")
            || low_r.contains("turret")
            || low_r.contains("doomsday")
            || low_r.contains("spawnmesh")
            || low_r.contains("shipspawn")
            || low_r.contains("skin/")
        {
            continue;
        }
        let bpath = if low_r.ends_with(".red") {
            format!("{}.black", &rpath[..rpath.len() - 4])
        } else {
            rpath.to_string()
        };
        let Ok(raw) = install.read_bytes(&bpath) else {
            continue;
        };
        let Ok(root_obj) = parse_black(&raw) else {
            continue;
        };
        // Exact Carbon `EveSOF::_addResolvedChild` / `DeclaredPlacement` (EveSOF.js:2340):
        // The hull child's SRT placement REPLACES the loaded root node's SRT (never double-added!).
        let ch_t = ch.get_vec3("translation").map(Vec3::from).unwrap_or(Vec3::ZERO);
        let ch_s = ch.get_vec3("scaling").map(Vec3::from).unwrap_or(Vec3::ONE);
        let ch_r = ch
            .get_vec4("rotation")
            .map(|r| {
                let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                if q.length_squared() > 0.001 { q.normalize() } else { Quat::IDENTITY }
            })
            .unwrap_or(Quat::IDENTITY);
        let root_override = if root_obj.get_bool("useSRT", true) {
            Some(Mat4::from_scale_rotation_translation(ch_s, ch_r, ch_t))
        } else {
            None
        };

        walk_child_fx(
            install,
            &root_obj,
            Mat4::IDENTITY,
            root_override,
            center,
            scale,
            &mut add_tex,
            &mut loaded_child_meshes,
            &mut vertices,
            &mut indices,
            &mut beacons,
            &mut child_fx,
            0,
        );
    }

    // Load Hull Decal Sets (`decalSets` — glowing window strips, landing strips, corporate markings,
    // and faction logos projected directly onto the hull's exact triangles!)
    for dset in hull_obj.get_obj_array("decalSets") {
        if !is_vis_allowed(dset.get_str("visibilityGroup")) {
            continue;
        }
        for item in dset.get_obj_array("items") {
            let usage = item.get_i32("usage", 0);
            // Support Standard (0), Cylindrical (3), GlowCylindrical (4), GlowStandard (5), Logo (6)
            // Skip KillCounter (1) and Hole (2)
            if !matches!(usage, 0 | 3 | 4 | 5 | 6) {
                continue;
            }
            let is_glow = matches!(usage, 4 | 5);
            let is_cyl = matches!(usage, 3 | 4);
            let ib_objs = item.get_obj_array("indexBuffers");
            let Some(ib0) = ib_objs.first() else {
                continue;
            };
            let raw_ib = ib0.get_indices("indexBuffer");
            if raw_ib.len() < 3 {
                continue;
            }
            let Some(pos) = item.get_vec3("position") else {
                continue;
            };
            let Some(scl) = item.get_vec3("scaling") else {
                continue;
            };
            if scl[0].abs() < 1e-4 || scl[1].abs() < 1e-4 || scl[2].abs() < 1e-4 {
                continue;
            }
            let rot = item
                .get_vec4("rotation")
                .map(|r| {
                    let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                    if q.length_squared() > 0.001 { q.normalize() } else { Quat::IDENTITY }
                })
                .unwrap_or(Quat::IDENTITY);
            let decal_mat = Mat4::from_scale_rotation_translation(Vec3::from(scl), rot, Vec3::from(pos));
            if decal_mat.determinant().abs() < 1e-12 {
                continue;
            }
            let inv_decal = decal_mat.inverse();

            // Resolve decal textures (from item.textures, plus faction.logoSet for USAGE_LOGO == 6)
            let mut main_tex_path = String::new();
            let mut mask_tex_path = String::new();
            for t in item.get_obj_array("textures") {
                let tn = t.get_str("name");
                let tp = modify_texture_res_path(install, t.get_str("resFilePath"), res_path_insert);
                if (is_glow && tn == "DecalGlowMap") || (!is_glow && tn == "DecalAlbedoMap") {
                    main_tex_path = tp;
                } else if tn == "DecalTransparencyMap" {
                    mask_tex_path = tp;
                }
            }
            if usage == 6 {
                let logo_slot = match item.get_i32("logoType", 0) {
                    1 => "Secondary",
                    2 => "Tertiary",
                    3 => "Marking_01",
                    4 => "Marking_02",
                    _ => "Primary",
                };
                if let Some(logo_obj) = logo_set.and_then(|ls| ls.get_obj(logo_slot)) {
                    for t in logo_obj.get_obj_array("textures") {
                        let tn = t.get_str("name");
                        let tp = t.get_str("resFilePath").to_string();
                        if tn == "DecalAlbedoMap" && main_tex_path.is_empty() {
                            main_tex_path = tp;
                        } else if tn == "DecalTransparencyMap" && mask_tex_path.is_empty() {
                            mask_tex_path = tp;
                        }
                    }
                }
            }
            if main_tex_path.is_empty() {
                continue;
            }
            let Some(tex_index) = add_tex(&main_tex_path, !is_glow) else {
                continue;
            };
            let mask_index = if !mask_tex_path.is_empty() {
                add_tex(&mask_tex_path, false)
            } else {
                None
            };

            let mut uv_xform = [1.0f32, 1.0, 0.0, 0.0];
            for p in item.get_obj_array("parameters") {
                match p.get_str("name") {
                    "DecalTextureScaling" => {
                        if let Some(v) = p.get_vec4("value") {
                            uv_xform[0] = if v[0].abs() > 1e-4 { v[0] } else { 1.0 };
                            uv_xform[1] = if v[1].abs() > 1e-4 { v[1] } else { 1.0 };
                        }
                    }
                    "DecalTextureOffset" => {
                        if let Some(v) = p.get_vec4("value") {
                            uv_xform[2] = v[0];
                            uv_xform[3] = v[1];
                        }
                    }
                    _ => {}
                }
            }

            let color = if is_glow {
                let gct = item.get_i32("glowColorType", 12);
                let c = faction_color(color_set, color_type_name(gct));
                if c.length_squared() < 1e-4 {
                    continue;
                }
                [c.x * 1.35, c.y * 1.35, c.z * 1.35, 1.0]
            } else {
                [1.0, 1.0, 1.0, 1.0]
            };

            // Emit projected decal triangles with exact [-1, 1]^3 box coordinates!
            let start = indices.len() as u32;
            let mut local_map: HashMap<u32, u32> = HashMap::new();
            for tri in raw_ib.chunks_exact(3) {
                if (tri[0] as usize) >= main_mesh.positions.len()
                    || (tri[1] as usize) >= main_mesh.positions.len()
                    || (tri[2] as usize) >= main_mesh.positions.len()
                {
                    continue;
                }
                for &vidx in tri {
                    let mapped = *local_map.entry(vidx).or_insert_with(|| {
                        let vi = vidx as usize;
                        let raw_p = Vec3::from(main_mesh.positions[vi]);
                        let n = Vec3::from(main_mesh.normals[vi]).normalize_or_zero();
                        let lp = inv_decal.transform_point3(raw_p);
                        let (u, v) = if is_cyl {
                            let angle = lp.z.atan2(lp.x) / std::f32::consts::TAU + 0.5;
                            (angle, 0.5 - lp.y * 0.5)
                        } else {
                            // Carbon EveSpaceObjectDecal: rows 1 & 2 of InvDecalMatrix (y & z in [-1, 1])!
                            (lp.z * 0.5 + 0.5, 0.5 - lp.y * 0.5)
                        };
                        let norm_p = (raw_p - center) / scale + n * 0.00018;
                        let out_idx = vertices.len() as u32;
                        vertices.push(EveVertex {
                            position: norm_p.to_array(),
                            blend_indices: [0; 4],
                            uv0: [u, v],
                            tangent: main_mesh.tangents[vi],
                            uv1: [if is_cyl { 0.0 } else { lp.x }, lp.y],
                            normal: n.to_array(),
                        });
                        out_idx
                    });
                    indices.push(mapped);
                }
            }
            let count = indices.len() as u32 - start;
            if count > 0 {
                child_fx.push(ChildFxSection {
                    start_index: start,
                    index_count: count,
                    tex_index,
                    mask_index,
                    color,
                    uv_xform,
                    additive: is_glow,
                    mode: if is_glow { 2 } else { 3 },
                });
            }
        }
    }

    // SpriteLineSets (runway & undock beacon chains) for ALL hulls!
    for set in hull_obj.get_obj_array("spriteLineSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        for light in set.get_obj_array("items") {
            let Some(pos) = light.get_vec3("position") else {
                continue;
            };
            let Some(sizes) = light.get_vec3("scaling") else {
                continue;
            };
            let p = (Vec3::from(pos) - center) / scale;
            let q = light
                .get_vec4("rotation")
                .map(|r| {
                    let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                    if q.length_squared() > 0.001 {
                        q.normalize()
                    } else {
                        Quat::IDENTITY
                    }
                })
                .unwrap_or(Quat::IDENTITY);
            let ring = light.get_bool("isCircle", false);
            let spacing = light.get_f32("spacing", 500.0);
            let count = (if ring { spacing } else { sizes[0] }).round().clamp(1.0, 96.0) as usize;
            let intensity = light.get_f32("intensity", 1.0).clamp(0.15, 4.0);
            let color =
                faction_color(color_set, color_type_name(light.get_i32("colorType", 18))) * intensity;
            if color.length_squared() < 1e-5 {
                continue;
            }
            let phase = light.get_f32("blinkPhase", 0.0);
            let step = light.get_f32("blinkPhaseShift", 0.0);
            let speed = light.get_f32("blinkRate", 0.15);
            let radius = (0.00065 * light.get_f32("maxScale", 1.0)).clamp(0.0007, 0.005);
            for k in 0..count {
                let a = (k as f32) * std::f32::consts::TAU / (count as f32);
                let delta = if ring {
                    Vec3::new(a.cos() * sizes[0], 0.0, a.sin() * sizes[2])
                } else {
                    Vec3::X * (k as f32 * spacing)
                };
                let lp = p + q * (delta / scale);
                beacons.push(BeaconVertex {
                    pos_size: [lp.x, lp.y, lp.z, radius],
                    color_phase: [
                        color.x * 0.85,
                        color.y * 0.85,
                        color.z * 0.85,
                        phase + k as f32 * step,
                    ],
                    dir_speed: [0.0, 0.0, 0.0, speed],
                });
            }
        }
    }

    // LightSets (docking bay & station structural lights) for ALL hulls!
    for set in hull_obj.get_obj_array("lightSets") {
        if !is_vis_allowed(set.get_str("visibilityGroup")) {
            continue;
        }
        for light in set.get_obj_array("items") {
            let Some(pos) = light.get_vec3("position") else {
                continue;
            };
            let p = (Vec3::from(pos) - center) / scale;
            let radius = (light.get_f32("radius", 500.0) / scale).clamp(0.0008, 0.028);
            let brightness = light.get_f32("brightness", 1.0).clamp(0.0, 4.0);
            let tint = if light.get_str("name").starts_with("MainUndock") {
                Vec3::new(0.22, 0.88, 1.0)
            } else {
                faction_color(
                    color_set,
                    color_type_name(light.get_i32("lightColor", 18)),
                )
            };
            if tint.length_squared() < 1e-5 {
                continue;
            }
            let c = tint * (brightness * 0.42);
            beacons.push(BeaconVertex {
                pos_size: [p.x, p.y, p.z, radius * 0.50],
                color_phase: [c.x, c.y, c.z, 0.0],
                dir_speed: [0.0; 4],
            });
        }
    }

    // Boosters ALWAYS go at the end of `beacons` so `thruster_count` slices the tail cleanly!
    let mut thruster_count = 0u32;
    if let Some(booster) = hull_obj.get_obj("booster") {
        for item in booster.get_obj_array("items") {
            let Some(m) = item.get_mat4("transform") else {
                continue;
            };
            let s0 = Vec3::new(m[0][0], m[0][1], m[0][2]).length();
            let s1 = Vec3::new(m[1][0], m[1][1], m[1][2]).length();
            let size = ((s0 + s1) * 0.76 / scale).clamp(0.005, 0.18);
            let pos = (Vec3::new(m[3][0], m[3][1], m[3][2]) - center) / scale;
            let dir = -Vec3::new(m[2][0], m[2][1], m[2][2]).normalize_or_zero();
            let tint = faction_light(color_set, "Booster").max(Vec3::new(0.04, 0.11, 0.21));
            beacons.push(BeaconVertex {
                pos_size: [pos.x, pos.y, pos.z, size],
                color_phase: [tint.x, tint.y, tint.z, -1.0],
                dir_speed: [dir.x, dir.y, dir.z, -1.0],
            });
            thruster_count += 1;
        }
    }

    Ok(SofHullData {
        vertices,
        indices,
        mounts,
        sections,
        beacons,
        thruster_count,
        projectors,
        displays,
        child_fx,
        textures,
    })
}

/// Exact Carbon `EveChildTransform::ComputeLocalTransform` (`EveChildTransform.js:69-76`).
fn node_local_transform(obj: &BlackObject) -> Mat4 {
    if obj.get_bool("staticTransform", false) || !obj.get_bool("useSRT", true) {
        if let Some(m) = obj.get_mat4("localTransform") {
            let mat = Mat4::from_cols_array_2d(&m);
            if mat != Mat4::ZERO {
                return mat;
            }
        }
    }
    let t = obj.get_vec3("translation").map(Vec3::from).unwrap_or(Vec3::ZERO);
    let s = obj.get_vec3("scaling").map(Vec3::from).unwrap_or(Vec3::ONE);
    let r = obj
        .get_vec4("rotation")
        .map(|r| {
            let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
            if q.length_squared() > 0.001 {
                q.normalize()
            } else {
                Quat::IDENTITY
            }
        })
        .unwrap_or(Quat::IDENTITY);
    Mat4::from_scale_rotation_translation(s, r, t)
}

#[allow(clippy::too_many_arguments)]
fn walk_child_fx<F>(
    install: &EveInstall,
    obj: &BlackObject,
    parent_xf: Mat4,
    local_override: Option<Mat4>,
    hull_center: Vec3,
    hull_scale: f32,
    add_tex: &mut F,
    mesh_cache: &mut HashMap<String, crate::eve::gr2::Gr2Mesh>,
    vertices: &mut Vec<EveVertex>,
    indices: &mut Vec<u32>,
    beacons: &mut Vec<BeaconVertex>,
    child_fx: &mut Vec<ChildFxSection>,
    depth: usize,
) where
    F: FnMut(&str, bool) -> Option<usize>,
{
    if depth > 12 {
        return;
    }
    if !obj.get_bool("display", true) {
        return;
    }
    let low_name = obj.get_str("name").to_ascii_lowercase();
    if low_name.contains("celebration")
        || low_name.contains("firework")
        || low_name.contains("opening")
        || low_name.contains("weekend")
    {
        return;
    }

    let local_xf = local_override.unwrap_or_else(|| node_local_transform(obj));
    let mut world_xf = parent_xf * local_xf;
    // Apply Carbon `EveChildModifierSRT` transform modifiers (EveChildModifierSRT.js:66)
    for m in obj.get_obj_array("transformModifiers") {
        if m.type_name == "EveChildModifierSRT" {
            let mt = m.get_vec3("translation").map(Vec3::from).unwrap_or(Vec3::ZERO);
            let ms = m.get_vec3("scaling").map(Vec3::from).unwrap_or(Vec3::ONE);
            let mr = m
                .get_vec4("rotation")
                .map(|r| {
                    let q = Quat::from_xyzw(r[0], r[1], r[2], r[3]);
                    if q.length_squared() > 0.001 { q.normalize() } else { Quat::IDENTITY }
                })
                .unwrap_or(Quat::IDENTITY);
            world_xf = world_xf * Mat4::from_scale_rotation_translation(ms, mr, mt);
        }
    }

    // Emit any lights attached to this container/mesh
    for light in obj.get_obj_array("lights") {
        if !light.get_bool("display", true) {
            continue;
        }
        let lpos = light.get_vec3("position").map(Vec3::from).unwrap_or(Vec3::ZERO);
        let wp = world_xf.transform_point3(lpos);
        let p = (wp - hull_center) / hull_scale;
        let col = light.get_vec4("color").unwrap_or([0.5, 0.8, 1.0, 1.0]);
        let bright = light.get_f32("brightness", 1.0).clamp(0.1, 3.0);
        let rad = (light.get_f32("radius", 600.0) / hull_scale * 0.28).clamp(0.0012, 0.016);
        beacons.push(BeaconVertex {
            pos_size: [p.x, p.y, p.z, rad],
            color_phase: [col[0] * bright * 0.55, col[1] * bright * 0.55, col[2] * bright * 0.55, 0.0],
            dir_speed: [0.0; 4],
        });
    }

    match obj.type_name.as_str() {
        "EveChildContainer" => {
            for child in obj.get_obj_array("objects") {
                walk_child_fx(
                    install,
                    child,
                    world_xf,
                    None,
                    hull_center,
                    hull_scale,
                    add_tex,
                    mesh_cache,
                    vertices,
                    indices,
                    beacons,
                    child_fx,
                    depth + 1,
                );
            }
        }
        "EveChildQuad" => {
            let wp = world_xf.w_axis.truncate();
            let p = (wp - hull_center) / hull_scale;
            let sx = world_xf.x_axis.truncate().length();
            let sy = world_xf.y_axis.truncate().length();
            let rad = ((sx + sy) * 0.5 / hull_scale * 0.35).clamp(0.0015, 0.018);
            let col = obj.get_vec4("color").unwrap_or([0.55, 0.82, 1.0, 1.0]);
            let bright = obj.get_f32("brightness", 1.0).clamp(0.1, 2.5);
            beacons.push(BeaconVertex {
                pos_size: [p.x, p.y, p.z, rad],
                color_phase: [col[0] * bright * 0.55, col[1] * bright * 0.55, col[2] * bright * 0.55, 0.0],
                dir_speed: [0.0; 4],
            });
        }
        "EveChildMesh" => {
            let Some(mesh_obj) = obj.get_obj("mesh") else {
                return;
            };
            let geo_path = mesh_obj.get_str("geometryResPath");
            if geo_path.is_empty() {
                return;
            }
            // Skip volumetric projector cones/tubes/unmasked light-box stubs that blow out without
            // custom ubershader scrolling; render all real Jita logos, billboard arrays, pulse windows,
            // translucent hangar shield, and crisp holographic signage!
            let low_geo = geo_path.to_ascii_lowercase();
            if low_geo.contains("treecone")
                || low_geo.contains("cone2_fixeduvs")
                || low_geo.contains("vortex/tree")
                || low_geo.contains("unitcube")
                || low_geo.contains("tubemesh")
                || low_geo.contains("soct_lightsource")
            {
                return;
            }

            let mut area_list: Vec<(&BlackObject, bool)> = Vec::new();
            for a in mesh_obj.get_obj_array("additiveAreas") {
                area_list.push((a, true));
            }
            for a in mesh_obj.get_obj_array("transparentAreas") {
                area_list.push((a, false));
            }
            for a in mesh_obj.get_obj_array("opaqueAreas") {
                area_list.push((a, false));
            }
            if area_list.is_empty() {
                return;
            }

            if !mesh_cache.contains_key(geo_path) {
                if let Ok(bytes) = install.read_bytes(geo_path) {
                    if let Ok(parsed) = parse_gr2(&bytes) {
                        mesh_cache.insert(geo_path.to_string(), parsed);
                    }
                }
            }
            let Some(gr2) = mesh_cache.get(geo_path) else {
                return;
            };
            if gr2.positions.is_empty() || gr2.indices.is_empty() {
                return;
            }

            let v_offset = vertices.len() as u32;
            for i in 0..gr2.positions.len() {
                let wp = world_xf.transform_point3(Vec3::from(gr2.positions[i]));
                let p = (wp - hull_center) / hull_scale;
                vertices.push(EveVertex {
                    position: p.to_array(),
                    blend_indices: [0; 4],
                    uv0: gr2.uv0[i],
                    tangent: gr2.tangents[i],
                    uv1: gr2.uv1[i],
                    normal: gr2.normals[i],
                });
            }

            for (area, is_additive) in area_list {
                if !area.get_bool("display", true) {
                    continue;
                }
                let Some(eff) = area.get_obj("effect") else {
                    continue;
                };
                // Pick primary diffuse/ad texture from `effect.resources`
                let mut diff_path = "";
                let mut mask_path = "";
                for r in eff.get_obj_array("resources") {
                    let rn = r.get_str("name");
                    let rp = r.get_str("resourcePath");
                    if rp.is_empty() {
                        continue;
                    }
                    if matches!(rn, "DiffuseMap" | "DiffuseMap1" | "TextureMap" | "ImageMap")
                        && diff_path.is_empty()
                    {
                        diff_path = rp;
                    } else if matches!(rn, "MaskMap" | "DiffuseMap2") && mask_path.is_empty() {
                        mask_path = rp;
                    }
                }
                if diff_path.is_empty() {
                    continue;
                }
                let low_diff = diff_path.to_ascii_lowercase();
                // Skip unmasked solid-white placeholder planes (e.g. `white.dds`/`whitebox_01*.dds` without a mask)
                if mask_path.is_empty()
                    && (low_diff.ends_with("/white.dds")
                        || low_diff.ends_with("/white_whitealpha.dds")
                        || low_diff.contains("whitebox_01"))
                {
                    continue;
                }
                let is_ad = low_diff.contains("advertisement") || low_diff.contains("logo");
                let is_shield = low_name.contains("shield")
                    || mask_path.to_ascii_lowercase().contains("holohole")
                    || diff_path.to_ascii_lowercase().contains("caustic");
                let Some(tex_index) = add_tex(diff_path, is_ad) else {
                    continue;
                };
                let mask_index = if !mask_path.is_empty() && !is_ad {
                    add_tex(mask_path, false)
                } else {
                    None
                };

                // Extract tint color from effect parameters
                let mut color = if is_ad {
                    [0.92, 0.92, 0.92, 1.0]
                } else if is_shield {
                    [0.14, 0.36, 0.52, 0.65]
                } else {
                    [0.65, 0.85, 1.0, 1.0]
                };
                for p in eff
                    .get_obj_array("parameters")
                    .iter()
                    .chain(eff.get_obj_array("constParameters").iter())
                {
                    let pn = p.get_str("name");
                    if matches!(pn, "DiffuseColor" | "Color" | "TintColor" | "MainColor") {
                        if let Some(v) = p.get_vec4("value") {
                            if v[0] + v[1] + v[2] > 0.01 {
                                let mx = v[0].max(v[1]).max(v[2]).max(1.0);
                                let cap = if is_shield { 0.35 } else if is_ad { 1.1 } else { 1.4 };
                                let s = (cap / mx).min(1.0);
                                color = [v[0] * s, v[1] * s, v[2] * s, v[3].clamp(0.2, 1.0)];
                            }
                        }
                    }
                }
                if is_shield {
                    // Translucent cyan hangar bay veil (interior girders clearly visible through it, like in-game Jita!)
                    color[0] *= 0.24;
                    color[1] *= 0.24;
                    color[2] *= 0.24;
                }

                let g_idx = area.get_i32("index", 0).max(0) as usize;
                let g_cnt = area.get_i32("count", 1).max(1) as usize;
                let start = indices.len() as u32;
                if gr2.groups.is_empty() {
                    for &idx in &gr2.indices {
                        indices.push(v_offset + idx);
                    }
                } else {
                    for gi in g_idx..(g_idx + g_cnt).min(gr2.groups.len()) {
                        let (gs, gc, _) = gr2.groups[gi];
                        let end = (gs + gc).min(gr2.indices.len() as u32);
                        for k in gs..end {
                            indices.push(v_offset + gr2.indices[k as usize]);
                        }
                    }
                }
                let count = indices.len() as u32 - start;
                if count > 0 {
                    let additive = is_additive || !is_ad;
                    child_fx.push(ChildFxSection {
                        start_index: start,
                        index_count: count,
                        tex_index,
                        mask_index,
                        color,
                        uv_xform: [1.0, 1.0, 0.0, 0.0],
                        additive,
                        mode: if additive { 0 } else { 1 },
                    });
                }
            }
        }
        _ => {}
    }
}
