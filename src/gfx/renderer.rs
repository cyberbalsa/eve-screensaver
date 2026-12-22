use anyhow::{Context, Result};
use glam::{Mat4, Vec2, Vec3, Vec4};
use std::ffi::CString;
use std::mem::size_of;
use std::path::Path;
use std::sync::Arc;
use windows::Win32::Graphics::Direct3D::D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CLEAR_DEPTH, D3D11_CPU_ACCESS_READ, D3D11_INPUT_ELEMENT_DESC,
    D3D11_INPUT_PER_INSTANCE_DATA, D3D11_INPUT_PER_VERTEX_DATA, D3D11_MAP_READ,
    D3D11_MAPPED_SUBRESOURCE, D3D11_TEXTURE2D_DESC, D3D11_USAGE_STAGING, D3D11_VIEWPORT,
    ID3D11Buffer, ID3D11Device, ID3D11DeviceContext, ID3D11InputLayout, ID3D11PixelShader,
    ID3D11RenderTargetView, ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8_UNORM, DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_FORMAT_R16G16_FLOAT,
    DXGI_FORMAT_R16G16B16A16_FLOAT, DXGI_SAMPLE_DESC,
};
use windows::core::PCSTR;

use crate::eve::EveInstall;
use crate::eve::sof::{BeaconVertex, EveVertex, MountInstance, ProjectorVertex};
use crate::gfx::assets::{AssetStore, GpuAsset, StarPointVertex};
use crate::gfx::eve_shaders::{
    EvePsMaterial, EvePsPerFrame, EvePsPerObject, EveShaderLibrary, EveVsPerFrame, EveVsPerObject,
};
use crate::gfx::{
    CommonStates, DepthTarget, RenderTarget, compile_hlsl, create_cbuffer, create_d3d11_device,
    create_dynamic_vbuffer, create_ps, create_vs, update_cbuffer, upload_dynamic_slice,
};
use crate::scenes::{Actor, MAX_LOCAL_LIGHTS, Scene};

const AUX_HLSL: &str = include_str!("shaders.hlsl");

#[repr(C)]
#[derive(Clone, Copy)]
struct CameraData {
    vp: [[f32; 4]; 4],
    previous_vp: [[f32; 4]; 4],
    sun_vp: [[f32; 4]; 4],
    inv_vp: [[f32; 4]; 4],
    eye_time: [f32; 4],
    forward: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    sun: [f32; 4],
    key: [f32; 4],
    ambient: [f32; 4],
    bounce: [f32; 4],
    fill: [f32; 4],
    fog: [f32; 4],
    weather: [f32; 4],
    sky: [f32; 4],
    sky_lift: [f32; 4],
    planet: [f32; 4],
    air: [f32; 4],
    size: [f32; 4],
    lens: [f32; 4],
    solar_uv: [f32; 4],
    lights: [[f32; 4]; MAX_LOCAL_LIGHTS * 2],
}

const MAX_FX_INSTANCES: usize = 512;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct FxInstance {
    a: [f32; 4],
    b: [f32; 4],
    c: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct ObjectData {
    world: [[f32; 4]; 4],
    old_world: [[f32; 4]; 4],
    normal_matrix: [[f32; 4]; 4],
    diffuse: [f32; 4],
    emission: [f32; 4],
    properties: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EffectsData {
    step: [f32; 4],
}

fn halton(mut index: u32, base: u32) -> f32 {
    let mut f = 1.0f32;
    let mut r = 0.0f32;
    while index > 0 {
        f /= base as f32;
        r += f * (index % base) as f32;
        index /= base;
    }
    r
}

fn mat4_hlsl(m: Mat4) -> [[f32; 4]; 4] {
    // `#pragma pack_matrix(row_major)` + `mul(v, M)` in `shaders.hlsl` matches `glam` column storage!
    m.to_cols_array_2d()
}

fn mat4_eve_rows(m: Mat4) -> [[f32; 4]; 4] {
    // EVE's real `.sm_hi` VS does `dp4(v, cb[0..3])`, so each float4 register is a matrix ROW!
    m.transpose().to_cols_array_2d()
}

/// Shared Direct3D 11 GPU device, EVE `.sm_hi` shader library, auxiliary shaders & asset store.
pub struct Studio {
    pub device: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
    pub states: CommonStates,
    pub eve_shaders: EveShaderLibrary,
    pub assets: Arc<AssetStore>,

    // Auxiliary HLSL shaders
    vs_fullscreen: ID3D11VertexShader,
    vs_shadow: ID3D11VertexShader,
    vs_shadow_inst: ID3D11VertexShader,
    vs_depth: ID3D11VertexShader,
    vs_depth_inst: ID3D11VertexShader,
    ps_shadow_ssao: ID3D11PixelShader,
    ps_composite_sky: ID3D11PixelShader,
    vs_star: ID3D11VertexShader,
    ps_star: ID3D11PixelShader,
    vs_planet: ID3D11VertexShader,
    ps_planet: ID3D11PixelShader,
    vs_beacon: ID3D11VertexShader,
    ps_lamp: ID3D11PixelShader,
    vs_trail: ID3D11VertexShader,
    ps_exhaust: ID3D11PixelShader,
    vs_beam: ID3D11VertexShader,
    ps_beam: ID3D11PixelShader,
    vs_tracer: ID3D11VertexShader,
    ps_tracer: ID3D11PixelShader,
    vs_burst: ID3D11VertexShader,
    ps_burst: ID3D11PixelShader,
    vs_panel: ID3D11VertexShader,
    ps_hologram: ID3D11PixelShader,
    vs_child_fx: ID3D11VertexShader,
    ps_child_fx: ID3D11PixelShader,
    ps_light_shafts: ID3D11PixelShader,
    ps_taa_resolve: ID3D11PixelShader,
    ps_bloom_shrink: ID3D11PixelShader,
    ps_bloom_expand: ID3D11PixelShader,
    ps_filmic_grade: ID3D11PixelShader,
    ps_present: ID3D11PixelShader,

    // Input layouts for auxiliary passes
    layout_mesh: ID3D11InputLayout,
    layout_mesh_inst: ID3D11InputLayout,
    layout_star: ID3D11InputLayout,
    layout_beacon: ID3D11InputLayout,
    layout_trail: ID3D11InputLayout,
    layout_panel: ID3D11InputLayout,

    // Dynamic constant buffers & shared FX instance VB
    vb_fx: ID3D11Buffer,
    cb_camera: ID3D11Buffer,
    cb_object: ID3D11Buffer,
    cb_effects: ID3D11Buffer,
    cb_eve_vs_frame: ID3D11Buffer,
    cb_eve_vs_obj: ID3D11Buffer,
    cb_eve_ps_mat: ID3D11Buffer,
    cb_eve_ps_frame: ID3D11Buffer,
    cb_eve_ps_obj: ID3D11Buffer,
}

impl Studio {
    pub fn new(install: Arc<EveInstall>) -> Result<Self> {
        let (device, ctx) = create_d3d11_device().context("Creating Direct3D 11 device")?;
        let states = CommonStates::new(&device)?;
        let eve_shaders =
            EveShaderLibrary::load(&device, &install).context("Loading EVE .sm_hi PBR shaders")?;
        let assets = Arc::new(AssetStore::new(device.clone(), install));

        let bc_fs = compile_hlsl(AUX_HLSL, "Fullscreen", "vs_5_0")?;
        let bc_shadow = compile_hlsl(AUX_HLSL, "ShadowVs", "vs_5_0")?;
        let bc_shadow_i = compile_hlsl(AUX_HLSL, "ShadowInstancedVs", "vs_5_0")?;
        let bc_depth = compile_hlsl(AUX_HLSL, "DepthPrepassVs", "vs_5_0")?;
        let bc_depth_i = compile_hlsl(AUX_HLSL, "DepthPrepassInstancedVs", "vs_5_0")?;
        let bc_ssao = compile_hlsl(AUX_HLSL, "ShadowSsaoPs", "ps_5_0")?;
        let bc_comp = compile_hlsl(AUX_HLSL, "CompositeAndSkyPs", "ps_5_0")?;
        let bc_star_v = compile_hlsl(AUX_HLSL, "StarVs", "vs_5_0")?;
        let bc_star_p = compile_hlsl(AUX_HLSL, "StarPs", "ps_5_0")?;
        let bc_plan_v = compile_hlsl(AUX_HLSL, "PlanetVs", "vs_5_0")?;
        let bc_plan_p = compile_hlsl(AUX_HLSL, "PlanetPs", "ps_5_0")?;
        let bc_beac_v = compile_hlsl(AUX_HLSL, "BeaconVs", "vs_5_0")?;
        let bc_lamp_p = compile_hlsl(AUX_HLSL, "LampPs", "ps_5_0")?;
        let bc_trail_v = compile_hlsl(AUX_HLSL, "TrailVs", "vs_5_0")?;
        let bc_exh_p = compile_hlsl(AUX_HLSL, "ExhaustPs", "ps_5_0")?;
        let bc_beam_v = compile_hlsl(AUX_HLSL, "BeamVs", "vs_5_0")?;
        let bc_beam_p = compile_hlsl(AUX_HLSL, "BeamPs", "ps_5_0")?;
        let bc_trc_v = compile_hlsl(AUX_HLSL, "TracerVs", "vs_5_0")?;
        let bc_trc_p = compile_hlsl(AUX_HLSL, "TracerPs", "ps_5_0")?;
        let bc_bst_v = compile_hlsl(AUX_HLSL, "BurstVs", "vs_5_0")?;
        let bc_bst_p = compile_hlsl(AUX_HLSL, "BurstPs", "ps_5_0")?;
        let bc_pan_v = compile_hlsl(AUX_HLSL, "PanelVs", "vs_5_0")?;
        let bc_holo_p = compile_hlsl(AUX_HLSL, "HologramPs", "ps_5_0")?;
        let bc_cfx_v = compile_hlsl(AUX_HLSL, "ChildFxVs", "vs_5_0")?;
        let bc_cfx_p = compile_hlsl(AUX_HLSL, "ChildFxPs", "ps_5_0")?;
        let bc_shafts = compile_hlsl(AUX_HLSL, "LightShaftsPs", "ps_5_0")?;
        let bc_taa = compile_hlsl(AUX_HLSL, "TaaResolvePs", "ps_5_0")?;
        let bc_shrink = compile_hlsl(AUX_HLSL, "BloomShrinkPs", "ps_5_0")?;
        let bc_expand = compile_hlsl(AUX_HLSL, "BloomExpandPs", "ps_5_0")?;
        let bc_grade = compile_hlsl(AUX_HLSL, "FilmicGradePs", "ps_5_0")?;
        let bc_pres = compile_hlsl(AUX_HLSL, "PresentPs", "ps_5_0")?;

        let layout_mesh = make_mesh_layout(&device, &bc_depth, false)?;
        let layout_mesh_inst = make_mesh_layout(&device, &bc_depth_i, true)?;
        let layout_star = make_star_layout(&device, &bc_star_v)?;
        let layout_beacon = make_beacon_layout(&device, &bc_beac_v)?;
        let layout_trail = make_trail_layout(&device, &bc_trail_v)?;
        let layout_panel = make_panel_layout(&device, &bc_pan_v)?;

        Ok(Self {
            vs_fullscreen: create_vs(&device, &bc_fs)?,
            vs_shadow: create_vs(&device, &bc_shadow)?,
            vs_shadow_inst: create_vs(&device, &bc_shadow_i)?,
            vs_depth: create_vs(&device, &bc_depth)?,
            vs_depth_inst: create_vs(&device, &bc_depth_i)?,
            ps_shadow_ssao: create_ps(&device, &bc_ssao)?,
            ps_composite_sky: create_ps(&device, &bc_comp)?,
            vs_star: create_vs(&device, &bc_star_v)?,
            ps_star: create_ps(&device, &bc_star_p)?,
            vs_planet: create_vs(&device, &bc_plan_v)?,
            ps_planet: create_ps(&device, &bc_plan_p)?,
            vs_beacon: create_vs(&device, &bc_beac_v)?,
            ps_lamp: create_ps(&device, &bc_lamp_p)?,
            vs_trail: create_vs(&device, &bc_trail_v)?,
            ps_exhaust: create_ps(&device, &bc_exh_p)?,
            vs_beam: create_vs(&device, &bc_beam_v)?,
            ps_beam: create_ps(&device, &bc_beam_p)?,
            vs_tracer: create_vs(&device, &bc_trc_v)?,
            ps_tracer: create_ps(&device, &bc_trc_p)?,
            vs_burst: create_vs(&device, &bc_bst_v)?,
            ps_burst: create_ps(&device, &bc_bst_p)?,
            vs_panel: create_vs(&device, &bc_pan_v)?,
            ps_hologram: create_ps(&device, &bc_holo_p)?,
            vs_child_fx: create_vs(&device, &bc_cfx_v)?,
            ps_child_fx: create_ps(&device, &bc_cfx_p)?,
            ps_light_shafts: create_ps(&device, &bc_shafts)?,
            ps_taa_resolve: create_ps(&device, &bc_taa)?,
            ps_bloom_shrink: create_ps(&device, &bc_shrink)?,
            ps_bloom_expand: create_ps(&device, &bc_expand)?,
            ps_filmic_grade: create_ps(&device, &bc_grade)?,
            ps_present: create_ps(&device, &bc_pres)?,
            layout_mesh,
            layout_mesh_inst,
            layout_star,
            layout_beacon,
            layout_trail,
            layout_panel,
            vb_fx: create_dynamic_vbuffer::<FxInstance>(&device, MAX_FX_INSTANCES)?,
            cb_camera: create_cbuffer::<CameraData>(&device)?,
            cb_object: create_cbuffer::<ObjectData>(&device)?,
            cb_effects: create_cbuffer::<EffectsData>(&device)?,
            cb_eve_vs_frame: create_cbuffer::<EveVsPerFrame>(&device)?,
            cb_eve_vs_obj: create_cbuffer::<EveVsPerObject>(&device)?,
            cb_eve_ps_mat: create_cbuffer::<EvePsMaterial>(&device)?,
            cb_eve_ps_frame: create_cbuffer::<EvePsPerFrame>(&device)?,
            cb_eve_ps_obj: create_cbuffer::<EvePsPerObject>(&device)?,
            device,
            ctx,
            states,
            eve_shaders,
            assets,
        })
    }
}

/// Per-shot temporal state (TAA history + graded output for cross-shot dissolves).
pub struct ShotBuffer {
    pub previous: RenderTarget,
    pub resolved: RenderTarget,
    pub graded: RenderTarget,
    pub last_vp: Mat4,
    pub last_actors: Vec<Mat4>,
    pub frame: u32,
}

impl ShotBuffer {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        Ok(Self {
            previous: RenderTarget::new(device, width, height, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            resolved: RenderTarget::new(device, width, height, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            graded: RenderTarget::new(device, width, height, DXGI_FORMAT_R8G8B8A8_UNORM)?,
            last_vp: Mat4::IDENTITY,
            last_actors: Vec::new(),
            frame: 0,
        })
    }

    pub fn reset(&mut self) {
        self.frame = 0;
        self.last_actors.clear();
    }
}

/// Full Direct3D 11 multi-pass HDR renderer combining EVE Online's real `.sm_hi` PBR shaders
/// with volumetric skyboxes, photosphere, planets, beacons, trails, TAA, bloom, and ACES grading.
pub struct Renderer {
    pub width: u32,
    pub height: u32,
    shadow_size: u32,
    shadow_depth: DepthTarget,
    depth: DepthTarget,
    ssao_rt: RenderTarget,
    shadow_rt: RenderTarget,
    hull_hdr: RenderTarget,
    hull_vel: RenderTarget,
    colour: RenderTarget,
    velocity: RenderTarget,
    shafts: RenderTarget,
    bloom: Vec<RenderTarget>,
    pub current: ShotBuffer,
    pub outgoing: ShotBuffer,
}

impl Renderer {
    pub fn new(studio: &Studio, width: u32, height: u32, high_shadow: bool) -> Result<Self> {
        let w = width.max(64);
        let h = height.max(64);
        let shadow_size = if high_shadow { 4096 } else { 2048 };
        let dev = &studio.device;

        let mut bloom = Vec::with_capacity(6);
        let mut bw = (w / 2).max(1);
        let mut bh = (h / 2).max(1);
        for _ in 0..6 {
            bloom.push(RenderTarget::new(dev, bw, bh, DXGI_FORMAT_R16G16B16A16_FLOAT)?);
            bw = (bw / 2).max(1);
            bh = (bh / 2).max(1);
        }

        Ok(Self {
            width: w,
            height: h,
            shadow_size,
            shadow_depth: DepthTarget::new(dev, shadow_size, shadow_size)?,
            depth: DepthTarget::new(dev, w, h)?,
            ssao_rt: RenderTarget::new(dev, w, h, DXGI_FORMAT_R8_UNORM)?,
            shadow_rt: RenderTarget::new(dev, w, h, DXGI_FORMAT_R8_UNORM)?,
            hull_hdr: RenderTarget::new(dev, w, h, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            hull_vel: RenderTarget::new(dev, w, h, DXGI_FORMAT_R16G16_FLOAT)?,
            colour: RenderTarget::new(dev, w, h, DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            velocity: RenderTarget::new(dev, w, h, DXGI_FORMAT_R16G16_FLOAT)?,
            shafts: RenderTarget::new(dev, (w / 2).max(1), (h / 2).max(1), DXGI_FORMAT_R16G16B16A16_FLOAT)?,
            bloom,
            current: ShotBuffer::new(dev, w, h)?,
            outgoing: ShotBuffer::new(dev, w, h)?,
        })
    }

    pub fn swap_buffers(&mut self) {
        std::mem::swap(&mut self.current, &mut self.outgoing);
        self.current.reset();
    }

    /// Renders a complete EVE Online scene into `self.current.graded`.
    pub fn render_scene(&mut self, studio: &Studio, scene: &Scene, use_outgoing: bool) -> Result<()> {
        let shot = if use_outgoing {
            &mut self.outgoing
        } else {
            &mut self.current
        };
        let ctx = &studio.ctx;
        let w = self.width as f32;
        let h = self.height as f32;
        let aspect = w / h;

        let jitter = if shot.frame > 0 {
            let k = (shot.frame % 16) + 1;
            Vec2::new((halton(k, 2) - 0.5) * 2.0 / w, (halton(k, 3) - 0.5) * 2.0 / h)
        } else {
            Vec2::ZERO
        };

        let view = scene.camera.view();
        let proj = scene.camera.projection(aspect, jitter);
        let proj_unjittered = scene.camera.projection(aspect, Vec2::ZERO);
        let vp = proj * view;
        let vp_unjittered = proj_unjittered * view;
        let inv_vp = vp.inverse();
        let prev_vp = if shot.frame > 0 {
            shot.last_vp
        } else {
            vp_unjittered
        };
        let sun_vp = scene.light_space();
        let sun_dir = scene.sun.normalize_or_zero();

        // Camera basis vectors matching `viewRay(uv)` in `shaders.hlsl`
        let cam_right = view.row(0).truncate() / proj.x_axis.x;
        let cam_up = view.row(1).truncate() / proj.y_axis.y;
        let cam_forward = -view.row(2).truncate();

        // Sun screen UV + angular radius for lens flare & god rays
        let sun_clip = vp_unjittered * Vec4::new(sun_dir.x, sun_dir.y, sun_dir.z, 0.0);
        let sun_in_front = sun_clip.w > 0.001;
        let (sun_u, sun_v, sun_vis) = if sun_in_front {
            let su = 0.5 * (sun_clip.x / sun_clip.w) + 0.5;
            let sv = 0.5 - 0.5 * (sun_clip.y / sun_clip.w);
            let edge = ((su - 0.5).abs().max((sv - 0.5).abs())).max(0.0);
            let vis = (1.0 - ((edge - 0.55) / 0.35).clamp(0.0, 1.0)) * scene.sun_glare.min(1.0);
            (su, sv, vis)
        } else {
            (0.0, 0.0, 0.0)
        };
        let solar_radius_uv = (scene.disc * proj_unjittered.y_axis.y * 0.5).max(0.002);

        let mut lights_arr = [[0.0f32; 4]; MAX_LOCAL_LIGHTS * 2];
        for (idx, l) in scene.lights.iter().take(MAX_LOCAL_LIGHTS).enumerate() {
            lights_arr[idx * 2] = [l.position.x, l.position.y, l.position.z, l.range];
            lights_arr[idx * 2 + 1] = [l.radiance.x, l.radiance.y, l.radiance.z, 0.0];
        }

        let cam_cb = CameraData {
            vp: mat4_hlsl(vp),
            previous_vp: mat4_hlsl(prev_vp),
            sun_vp: mat4_hlsl(sun_vp),
            inv_vp: mat4_hlsl(inv_vp),
            eye_time: [
                scene.camera.eye.x,
                scene.camera.eye.y,
                scene.camera.eye.z,
                scene.seconds,
            ],
            forward: [cam_forward.x, cam_forward.y, cam_forward.z, 0.0],
            right: [cam_right.x, cam_right.y, cam_right.z, jitter.x],
            up: [cam_up.x, cam_up.y, cam_up.z, jitter.y],
            sun: [sun_dir.x, sun_dir.y, sun_dir.z, scene.sun_glare],
            key: [scene.sunlight.x, scene.sunlight.y, scene.sunlight.z, scene.disc],
            ambient: [
                scene.ambient.x,
                scene.ambient.y,
                scene.ambient.z,
                (2.0 * scene.shadow_size) / (self.shadow_size as f32),
            ],
            bounce: [
                scene.bounce.x,
                scene.bounce.y,
                scene.bounce.z,
                1.0 / (self.shadow_size as f32),
            ],
            fill: [
                scene.fill_axis.x,
                scene.fill_axis.y,
                scene.fill_axis.z,
                scene.lights.len().min(MAX_LOCAL_LIGHTS) as f32,
            ],
            fog: [scene.mist.x, scene.mist.y, scene.mist.z, scene.density],
            weather: [0.0, 0.0, 0.0, scene.sky_yaw],
            sky: [scene.sky_tint.x, scene.sky_tint.y, scene.sky_tint.z, scene.stars],
            sky_lift: [scene.sky_lift.x, scene.sky_lift.y, scene.sky_lift.z, 0.0],
            planet: scene.limb.to_array(),
            air: [scene.air.x, scene.air.y, scene.air.z, 0.0],
            size: [1.0 / w, 1.0 / h, w, h],
            lens: [
                scene.exposure,
                scene.bloom,
                0.0,
                if shot.frame > 0 { 1.0 } else { 0.0 },
            ],
            solar_uv: [sun_u, sun_v, sun_vis, solar_radius_uv],
            lights: lights_arr,
        };
        update_cbuffer(ctx, &studio.cb_camera, &cam_cb);

        // Fetch GPU assets for all actors (supports `"hull"` and `"hull@skin"` keys)
        let mut actor_assets: Vec<Option<Arc<GpuAsset>>> = Vec::with_capacity(scene.actors.len());
        for a in &scene.actors {
            actor_assets.push(studio.assets.get(&a.asset_key()).ok());
        }

        // Fixed scene assets
        let sky_asset = studio.assets.get(scene.sky)?;
        let refl_asset = studio
            .assets
            .get(&scene.refl_sky_key())
            .unwrap_or_else(|_| sky_asset.clone());
        let stardust = studio.assets.get("stardust")?;
        let systems = studio.assets.get("systems")?;
        let temperatures = studio.assets.get("temperatures")?;
        let guide = studio.assets.get("guide")?;
        let lamp = studio.assets.get("lamp")?;
        let wake = studio.assets.get("wake")?;
        let exhaust = studio.assets.get("exhaust")?;
        let faculae = studio.assets.get("faculae")?;
        let convection = studio.assets.get("convection")?;
        let radiation = studio.assets.get(scene.spectral_type)?;
        let plasma = studio.assets.get(if matches!(scene.spectral_type, "blue" | "white") {
            "cold"
        } else {
            "flare"
        })?;
        let starburst = studio.assets.get("starburst")?;
        let lens_tex = studio.assets.get("lens")?;
        let streak_tex = studio.assets.get("streak")?;

        let prev_worlds: Vec<Mat4> = (0..scene.actors.len())
            .map(|i| {
                if shot.frame > 0 && i < shot.last_actors.len() {
                    shot.last_actors[i]
                } else {
                    scene.actors[i].world
                }
            })
            .collect();

        unsafe {
            ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            ctx.RSSetState(&studio.states.raster_cull_none);
            let aux_samplers = [
                Some(studio.states.linear_clamp.clone()),
                Some(studio.states.linear_wrap.clone()),
                Some(studio.states.aniso_wrap.clone()),
                Some(studio.states.shadow_cmp.clone()),
            ];
            ctx.PSSetSamplers(0, Some(&aux_samplers));

            // ----------------------------------------------------------------
            // PASS 1: Sun Shadow Map
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            set_viewport(ctx, self.shadow_size as f32, self.shadow_size as f32);
            ctx.OMSetRenderTargets(None, Some(&self.shadow_depth.dsv));
            ctx.ClearDepthStencilView(&self.shadow_depth.dsv, D3D11_CLEAR_DEPTH.0 as u32, 1.0, 0);
            ctx.OMSetDepthStencilState(&studio.states.depth_standard, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.PSSetShader(None, None);
            ctx.VSSetConstantBuffers(
                0,
                Some(&[Some(studio.cb_camera.clone()), Some(studio.cb_object.clone())]),
            );

            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() || !actor.casts {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                draw_depth_only_actor(studio, actor, asset, true);
            }

            // ----------------------------------------------------------------
            // PASS 2: Reverse-Z Main Depth Prepass (Ships & Stations)
            // ----------------------------------------------------------------
            set_viewport(ctx, w, h);
            ctx.OMSetRenderTargets(None, Some(&self.depth.dsv));
            ctx.ClearDepthStencilView(&self.depth.dsv, D3D11_CLEAR_DEPTH.0 as u32, 0.0, 0);
            ctx.OMSetDepthStencilState(&studio.states.depth_reverse, 0);

            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                draw_depth_only_actor(studio, actor, asset, false);
            }

            // ----------------------------------------------------------------
            // PASS 3: Screen-Space PCF Shadow + Contact SSAO (feeds EVE .sm_hi)
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.OMSetRenderTargets(
                Some(&[Some(self.ssao_rt.rtv.clone()), Some(self.shadow_rt.rtv.clone())]),
                None,
            );
            ctx.OMSetDepthStencilState(&studio.states.depth_off, 0);
            ctx.IASetInputLayout(None);
            ctx.VSSetShader(&studio.vs_fullscreen, None);
            ctx.PSSetShader(&studio.ps_shadow_ssao, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(studio.cb_camera.clone())]));
            ctx.PSSetShaderResources(
                0,
                Some(&[
                    Some(self.depth.srv.clone()),
                    Some(self.shadow_depth.srv.clone()),
                ]),
            );
            ctx.Draw(3, 0);

            // ----------------------------------------------------------------
            // PASS 4: EVE ONLINE REAL `.sm_hi` DX11 PBR HULL PASS!
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.OMSetRenderTargets(
                Some(&[Some(self.hull_hdr.rtv.clone()), Some(self.hull_vel.rtv.clone())]),
                Some(&self.depth.dsv),
            );
            ctx.ClearRenderTargetView(&self.hull_hdr.rtv, &[0.0, 0.0, 0.0, 0.0]);
            ctx.ClearRenderTargetView(&self.hull_vel.rtv, &[0.0, 0.0, 0.0, 0.0]);
            ctx.OMSetDepthStencilState(&studio.states.depth_reverse_readonly, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);

            // Prepare EVE VS CB1 (`PerFrame`) & PS CB2 (`PerFrame`)
            let mut eve_vs_frame = EveVsPerFrame::default();
            eve_vs_frame.data[3] = [
                scene.camera.eye.x,
                scene.camera.eye.y,
                scene.camera.eye.z,
                1.0,
            ];
            let vp_rows = mat4_eve_rows(vp);
            let prev_vp_rows = mat4_eve_rows(prev_vp);
            for r in 0..4 {
                eve_vs_frame.data[4 + r] = vp_rows[r];
                eve_vs_frame.data[28 + r] = prev_vp_rows[r];
            }
            update_cbuffer(ctx, &studio.cb_eve_vs_frame, &eve_vs_frame);

            let azimuth = scene.sky_yaw * std::f32::consts::TAU;
            let (s_az, c_az) = azimuth.sin_cos();
            let mut eve_ps_frame = EvePsPerFrame::default();
            // ViewInverseTransposeMat (c0..c3) and ViewMat (c4..c7) per `EveSpaceScenePerFrame.fxh`
            let view_inv_t = mat4_eve_rows(view.inverse().transpose());
            let view_rows = mat4_eve_rows(view);
            for r in 0..4 {
                eve_ps_frame.data[r] = view_inv_t[r];
                eve_ps_frame.data[4 + r] = view_rows[r];
            }
            // EnvMap yaw rotation matrix matching `celestial()` in `shaders.hlsl`
            eve_ps_frame.data[8] = [c_az, 0.0, -s_az, 0.0];
            eve_ps_frame.data[9] = [0.0, 1.0, 0.0, 0.0];
            eve_ps_frame.data[10] = [-s_az, 0.0, -c_az, 0.0];
            // Sun direction & radiance (EVE `.sm_hi` does NOT divide diffuse by PI and multiplies specular by PI,
            // so native EVE SunColor is physically radiance / PI!)
            let sun_scale = 0.36;
            eve_ps_frame.data[12] = [sun_dir.x, sun_dir.y, sun_dir.z, 0.0];
            eve_ps_frame.data[13] = [
                scene.sunlight.x * sun_scale,
                scene.sunlight.y * sun_scale,
                scene.sunlight.z * sun_scale,
                0.92, // Diffuse IBL roughness -> smooth mip-6 ambient sky fill matching real EVE
            ];
            // PerFramePS.AmbientColor (c14.xyz) + ReflectionIntensity (c14.w) per `EveSpaceScenePerFrame.fxh`!
            // Real EVE `.sm_hi` derives all indirect diffuse + specular IBL from `t0 * cb2[14].w`,
            // so scaling `cb2[14].w` to ~3.45*sky_luma matches in-game shadow-side steel readability!
            let amb_luma = (scene.ambient.x * 0.25 + scene.ambient.y * 0.55 + scene.ambient.z * 0.20)
                .clamp(0.14, 0.36);
            let amb_col = Vec3::splat(amb_luma).lerp(scene.ambient, 0.38) * 0.52;
            let sky_luma = (scene.sky_tint.x * 0.25
                + scene.sky_tint.y * 0.55
                + scene.sky_tint.z * 0.20)
                .clamp(0.75, 1.45);
            eve_ps_frame.data[14] = [amb_col.x, amb_col.y, amb_col.z, 3.45 * sky_luma];
            // Disable EVE built-in fog (applied cleanly once in CompositeAndSkyPs)
            eve_ps_frame.data[15] = [0.0, 0.0, 0.0, 0.0];
            // ViewportOffset/ViewportSize (c16) & TargetResolution/DepthMapSampleCount (c17) per `EveSpaceScenePerFrame.fxh`
            eve_ps_frame.data[16] = [0.0, 0.0, w, h];
            eve_ps_frame.data[17] = [w, h, 1.0, 0.0];
            // Texture mip bias + gamma power = 1.0 (exact extended sRGB -> inverted losslessly!)
            eve_ps_frame.data[21] = [0.0, -0.35, 0.0, 1.0];
            update_cbuffer(ctx, &studio.cb_eve_ps_frame, &eve_ps_frame);

            // Bind EVE samplers: s0 = aniso_wrap (for textures & cubemap), s1/s2 = linear_wrap
            let eve_samplers = [
                Some(studio.states.aniso_wrap.clone()),
                Some(studio.states.linear_wrap.clone()),
                Some(studio.states.linear_wrap.clone()),
                Some(studio.states.linear_clamp.clone()),
            ];
            ctx.PSSetSamplers(0, Some(&eve_samplers));

            // Bind EVE VS & PS constant buffers
            ctx.VSSetConstantBuffers(
                0,
                Some(&[
                    None,
                    Some(studio.cb_eve_vs_frame.clone()),
                    None,
                    Some(studio.cb_eve_vs_obj.clone()),
                ]),
            );
            ctx.PSSetConstantBuffers(
                0,
                Some(&[
                    Some(studio.cb_eve_ps_mat.clone()),
                    None,
                    Some(studio.cb_eve_ps_frame.clone()),
                    None,
                    Some(studio.cb_eve_ps_obj.clone()),
                ]),
            );

            let env_srv = &refl_asset.textures[0];
            // Compute exact Carbon L1 SH secondary lighting (`Tr2ShLightingManager::_PackL1` -> cb4[15..17])!
            // Combines neutral-balanced ambient sky irradiance (L0) with directional planet/nebula bounce (L1).
            let sh_luma = (scene.ambient.x * 0.25 + scene.ambient.y * 0.55 + scene.ambient.z * 0.20)
                .clamp(0.14, 0.36);
            let sh_l0 = Vec3::splat(sh_luma).lerp(scene.ambient, 0.35) * 1.15;
            let bounce_dir = scene.fill_axis.normalize_or_zero();
            let b_luma = (scene.bounce.x * 0.25 + scene.bounce.y * 0.55 + scene.bounce.z * 0.20)
                .clamp(0.10, 0.45);
            let sh_l1_col = Vec3::splat(b_luma).lerp(scene.bounce, 0.40) * 0.55;
            let sh_coeffs = [
                [bounce_dir.x * sh_l1_col.x, bounce_dir.y * sh_l1_col.x, bounce_dir.z * sh_l1_col.x, sh_l0.x],
                [bounce_dir.x * sh_l1_col.y, bounce_dir.y * sh_l1_col.y, bounce_dir.z * sh_l1_col.y, sh_l0.y],
                [bounce_dir.x * sh_l1_col.z, bounce_dir.y * sh_l1_col.z, bounce_dir.z * sh_l1_col.z, sh_l0.z],
            ];
            let screen_size = [w, h, 1.0 / w, 1.0 / h];
            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                draw_eve_pbr_actor(
                    studio,
                    actor,
                    prev_worlds[idx],
                    asset,
                    env_srv,
                    &self.ssao_rt.srv,
                    &self.shadow_rt.srv,
                    sh_coeffs,
                    screen_size,
                );
            }

            // ----------------------------------------------------------------
            // PASS 5: Composite EVE Linear HDR Hulls + Local Lights + EVE Skybox + Sun
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.PSSetSamplers(0, Some(&aux_samplers));
            ctx.OMSetRenderTargets(
                Some(&[Some(self.colour.rtv.clone()), Some(self.velocity.rtv.clone())]),
                None,
            );
            ctx.OMSetDepthStencilState(&studio.states.depth_off, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.IASetInputLayout(None);
            ctx.VSSetShader(&studio.vs_fullscreen, None);
            ctx.PSSetShader(&studio.ps_composite_sky, None);
            ctx.PSSetConstantBuffers(0, Some(&[Some(studio.cb_camera.clone())]));
            ctx.PSSetShaderResources(
                0,
                Some(&[
                    Some(self.hull_hdr.srv.clone()),
                    Some(self.hull_vel.srv.clone()),
                    Some(self.depth.srv.clone()),
                    Some(sky_asset.textures[0].clone()),
                    Some(stardust.textures[0].clone()),
                    Some(faculae.textures[0].clone()),
                    Some(convection.textures[0].clone()),
                    Some(radiation.textures[0].clone()),
                    Some(plasma.textures[0].clone()),
                ]),
            );
            ctx.Draw(3, 0);

            // ----------------------------------------------------------------
            // PASS 6: Additive EVE Star Catalogue (`universe_emitter.gr2`)
            // ----------------------------------------------------------------
            if scene.stars > 0.001 {
                if let Some(star_vb) = systems.vertices.as_ref() {
                    unbind_srvs(ctx, 16);
                    ctx.OMSetRenderTargets(Some(&[Some(self.colour.rtv.clone())]), Some(&self.depth.dsv));
                    ctx.OMSetDepthStencilState(&studio.states.depth_reverse_readonly, 0);
                    ctx.OMSetBlendState(&studio.states.blend_additive, None, 0xFFFF_FFFF);
                    ctx.IASetInputLayout(&studio.layout_star);
                    let stride = size_of::<StarPointVertex>() as u32;
                    let offset = 0u32;
                    ctx.IASetVertexBuffers(0, 1, Some(&Some(star_vb.clone())), Some(&stride), Some(&offset));
                    ctx.VSSetShader(&studio.vs_star, None);
                    ctx.PSSetShader(&studio.ps_star, None);
                    ctx.VSSetConstantBuffers(0, Some(&[Some(studio.cb_camera.clone())]));
                    ctx.PSSetConstantBuffers(0, Some(&[Some(studio.cb_camera.clone())]));
                    ctx.PSSetShaderResources(
                        0,
                        Some(&[
                            Some(guide.textures[0].clone()),
                            Some(temperatures.textures[0].clone()),
                        ]),
                    );
                    ctx.DrawInstanced(6, systems.vertex_count, 0, 0);
                }
            }

            // ----------------------------------------------------------------
            // PASS 7: EVE Planets (`planetsphere.gr2`)
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.OMSetRenderTargets(
                Some(&[Some(self.colour.rtv.clone()), Some(self.velocity.rtv.clone())]),
                Some(&self.depth.dsv),
            );
            ctx.OMSetDepthStencilState(&studio.states.depth_reverse, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.IASetInputLayout(&studio.layout_mesh);
            ctx.VSSetShader(&studio.vs_planet, None);
            ctx.PSSetShader(&studio.ps_planet, None);
            ctx.VSSetConstantBuffers(
                0,
                Some(&[Some(studio.cb_camera.clone()), Some(studio.cb_object.clone())]),
            );
            ctx.PSSetConstantBuffers(
                0,
                Some(&[Some(studio.cb_camera.clone()), Some(studio.cb_object.clone())]),
            );

            for (idx, actor) in scene.actors.iter().enumerate() {
                let Some(surface) = actor.surface else {
                    continue;
                };
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                draw_planet_actor(studio, scene, actor, prev_worlds[idx], asset, surface);
            }

            // ----------------------------------------------------------------
            // PASS 8: Additive Beacons, Boosters, Exhaust Trails, Repairs & Holograms
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.OMSetRenderTargets(Some(&[Some(self.colour.rtv.clone())]), Some(&self.depth.dsv));
            ctx.OMSetDepthStencilState(&studio.states.depth_reverse_readonly, 0);
            ctx.OMSetBlendState(&studio.states.blend_additive, None, 0xFFFF_FFFF);
            ctx.VSSetConstantBuffers(
                0,
                Some(&[Some(studio.cb_camera.clone()), Some(studio.cb_object.clone())]),
            );
            ctx.PSSetConstantBuffers(
                0,
                Some(&[Some(studio.cb_camera.clone()), Some(studio.cb_object.clone())]),
            );

            // 8a. Beacons & Thruster Flares
            ctx.IASetInputLayout(&studio.layout_beacon);
            ctx.VSSetShader(&studio.vs_beacon, None);
            ctx.PSSetShader(&studio.ps_lamp, None);
            ctx.PSSetShaderResources(0, Some(&[Some(lamp.textures[0].clone())]));
            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                if asset.beacon_count == 0 {
                    continue;
                }
                let Some(b_vb) = asset.beacons.as_ref() else {
                    continue;
                };
                let obj = ObjectData {
                    world: mat4_hlsl(actor.world),
                    old_world: mat4_hlsl(prev_worlds[idx]),
                    normal_matrix: mat4_hlsl(Mat4::IDENTITY),
                    diffuse: [actor.colour.x, actor.colour.y, actor.colour.z, 1.0],
                    emission: [actor.bend.x, actor.bend.y, actor.throttle, actor.glow],
                    properties: [
                        if matches!(actor.mesh, "jita" | "keepstar" | "port1" | "port9") {
                            1.0
                        } else {
                            0.0
                        },
                        0.0,
                        0.0,
                        1.0,
                    ],
                };
                update_cbuffer(ctx, &studio.cb_object, &obj);
                let stride = size_of::<BeaconVertex>() as u32;
                let offset = 0u32;
                ctx.IASetVertexBuffers(0, 1, Some(&Some(b_vb.clone())), Some(&stride), Some(&offset));
                ctx.DrawInstanced(6, asset.beacon_count, 0, 0);
            }

            // 8b. Volumetric Booster Exhaust Trails (`volumetrictrail.gr2`)
            if let (Some(wake_vb), Some(wake_ib)) = (wake.vertices.as_ref(), wake.indices.as_ref()) {
                ctx.IASetInputLayout(&studio.layout_trail);
                ctx.VSSetShader(&studio.vs_trail, None);
                ctx.PSSetShader(&studio.ps_exhaust, None);
                ctx.PSSetShaderResources(0, Some(&[Some(exhaust.textures[0].clone())]));
                ctx.IASetIndexBuffer(wake_ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
                for (idx, actor) in scene.actors.iter().enumerate() {
                    if actor.surface.is_some() || actor.throttle <= 0.01 {
                        continue;
                    }
                    let Some(asset) = actor_assets[idx].as_ref() else {
                        continue;
                    };
                    if asset.thruster_count == 0 {
                        continue;
                    }
                    let Some(b_vb) = asset.beacons.as_ref() else {
                        continue;
                    };
                    let obj = ObjectData {
                        world: mat4_hlsl(actor.world),
                        old_world: mat4_hlsl(prev_worlds[idx]),
                        normal_matrix: mat4_hlsl(Mat4::IDENTITY),
                        diffuse: [1.0, 1.0, 1.0, 1.0],
                        emission: [actor.bend.x, actor.bend.y, actor.bend.z, actor.throttle],
                        properties: [0.0; 4],
                    };
                    update_cbuffer(ctx, &studio.cb_object, &obj);
                    let strides = [size_of::<EveVertex>() as u32, size_of::<BeaconVertex>() as u32];
                    let offsets = [0u32, 0u32];
                    ctx.IASetVertexBuffers(
                        0,
                        2,
                        Some([Some(wake_vb.clone()), Some(b_vb.clone())].as_ptr()),
                        Some(strides.as_ptr()),
                        Some(offsets.as_ptr()),
                    );
                    // Boosters are stored at the END of `asset.beacons` (`beacon_count - thruster_count .. beacon_count`)
                    let first_thruster = asset.beacon_count.saturating_sub(asset.thruster_count);
                    ctx.DrawIndexedInstanced(
                        wake.index_count,
                        asset.thruster_count,
                        0,
                        0,
                        first_thruster,
                    );
                }
            }

            // 8c. Tactical Beams (ORE Repair, Lasers, Disintegrators, Doomsday, Mining, Cyno Pillars)
            if !scene.beams.is_empty() {
                if let (Some(wake_vb), Some(wake_ib), Ok(tether), Ok(pulse)) = (
                    wake.vertices.as_ref(),
                    wake.indices.as_ref(),
                    studio.assets.get("tether"),
                    studio.assets.get("pulse"),
                ) {
                    ctx.IASetInputLayout(&studio.layout_mesh);
                    ctx.VSSetShader(&studio.vs_beam, None);
                    ctx.PSSetShader(&studio.ps_beam, None);
                    ctx.PSSetShaderResources(
                        0,
                        Some(&[
                            Some(tether.textures[0].clone()),
                            Some(pulse.textures[0].clone()),
                        ]),
                    );
                    let stride = size_of::<EveVertex>() as u32;
                    let offset = 0u32;
                    ctx.IASetVertexBuffers(0, 1, Some(&Some(wake_vb.clone())), Some(&stride), Some(&offset));
                    ctx.IASetIndexBuffer(wake_ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
                    for b in &scene.beams {
                        let mut world = mat4_hlsl(Mat4::IDENTITY);
                        world[0] = [b.color.x, b.color.y, b.color.z, b.width];
                        let obj = ObjectData {
                            world,
                            old_world: mat4_hlsl(Mat4::IDENTITY),
                            normal_matrix: mat4_hlsl(Mat4::IDENTITY),
                            diffuse: [b.origin.x, b.origin.y, b.origin.z, b.phase],
                            emission: [b.contact.x, b.contact.y, b.contact.z, b.strength],
                            properties: [b.pulse_speed, (b.style as u32) as f32, 0.0, 0.0],
                        };
                        update_cbuffer(ctx, &studio.cb_object, &obj);
                        ctx.DrawIndexed(wake.index_count, 0, 0);
                    }
                }
            }

            // 8c2 & 8c3. Instanced Projectile Tracers & Shield/Explosion/Cyno Burst Sprites
            if !scene.tracers.is_empty() || !scene.bursts.is_empty() {
                let mut fx_buf: Vec<FxInstance> = Vec::with_capacity(
                    (scene.tracers.len() + scene.bursts.len()).min(MAX_FX_INSTANCES),
                );
                for t in &scene.tracers {
                    if fx_buf.len() >= MAX_FX_INSTANCES {
                        break;
                    }
                    fx_buf.push(FxInstance {
                        a: [t.head.x, t.head.y, t.head.z, t.width],
                        b: [t.tail.x, t.tail.y, t.tail.z, (t.style as u32) as f32],
                        c: [t.color.x, t.color.y, t.color.z, t.intensity],
                    });
                }
                let nt = fx_buf.len() as u32;
                for b in &scene.bursts {
                    if fx_buf.len() >= MAX_FX_INSTANCES {
                        break;
                    }
                    fx_buf.push(FxInstance {
                        a: [b.position.x, b.position.y, b.position.z, b.radius],
                        b: [b.color.x, b.color.y, b.color.z, b.intensity],
                        c: [b.phase, (b.style as u32) as f32, 0.0, 0.0],
                    });
                }
                let nb = (fx_buf.len() as u32).saturating_sub(nt);
                upload_dynamic_slice(ctx, &studio.vb_fx, &fx_buf);

                let fx_stride = size_of::<FxInstance>() as u32;
                let fx_offset = 0u32;
                ctx.IASetInputLayout(&studio.layout_beacon);
                ctx.IASetVertexBuffers(0, 1, Some(&Some(studio.vb_fx.clone())), Some(&fx_stride), Some(&fx_offset));

                if nt > 0 {
                    ctx.VSSetShader(&studio.vs_tracer, None);
                    ctx.PSSetShader(&studio.ps_tracer, None);
                    ctx.PSSetShaderResources(0, Some(&[Some(exhaust.textures[0].clone())]));
                    ctx.DrawInstanced(6, nt, 0, 0);
                }
                if nb > 0 {
                    ctx.VSSetShader(&studio.vs_burst, None);
                    ctx.PSSetShader(&studio.ps_burst, None);
                    ctx.PSSetShaderResources(
                        0,
                        Some(&[
                            Some(lamp.textures[0].clone()),
                            Some(lens_tex.textures[0].clone()),
                            Some(starburst.textures[0].clone()),
                            Some(streak_tex.textures[0].clone()),
                        ]),
                    );
                    ctx.DrawInstanced(6, nb, 0, nt);
                }
            }

            // 8d. Station Holograms, Docking Shields & Billboards
            let projection_tex = studio.assets.get("projection").ok();
            ctx.IASetInputLayout(&studio.layout_panel);
            ctx.VSSetShader(&studio.vs_panel, None);
            ctx.PSSetShader(&studio.ps_hologram, None);
            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                if asset.displays.is_empty() {
                    continue;
                }
                let Some(p_vb) = asset.projectors.as_ref() else {
                    continue;
                };
                let stride = size_of::<ProjectorVertex>() as u32;
                let offset = 0u32;
                ctx.IASetVertexBuffers(0, 1, Some(&Some(p_vb.clone())), Some(&stride), Some(&offset));
                for disp in &asset.displays {
                    let obj = ObjectData {
                        world: mat4_hlsl(actor.world),
                        old_world: mat4_hlsl(prev_worlds[idx]),
                        normal_matrix: mat4_hlsl(Mat4::IDENTITY),
                        diffuse: [1.0; 4],
                        emission: [0.0; 4],
                        properties: [disp.grid.max(1) as f32, disp.mode as f32, 0.0, actor.glow],
                    };
                    update_cbuffer(ctx, &studio.cb_object, &obj);
                    let t0 = asset
                        .textures
                        .get(disp.layer_tex)
                        .unwrap_or(&studio.eve_shaders.default_white);
                    let t1 = asset
                        .textures
                        .get(disp.mask_tex)
                        .unwrap_or(&studio.eve_shaders.default_white);
                    let t2 = projection_tex
                        .as_ref()
                        .and_then(|p| p.textures.first())
                        .unwrap_or(&studio.eve_shaders.default_white);
                    ctx.PSSetShaderResources(
                        0,
                        Some(&[Some(t0.clone()), Some(t1.clone()), Some(t2.clone())]),
                    );
                    ctx.DrawInstanced(6, disp.count, 0, disp.first);
                }
            }

            // 8e. EVE Runtime Child FX Meshes (Jita 4-4 3D logo, superwide/square/tall billboards, pulse windows!)
            ctx.IASetInputLayout(&studio.layout_mesh);
            ctx.VSSetShader(&studio.vs_child_fx, None);
            ctx.PSSetShader(&studio.ps_child_fx, None);
            for (idx, actor) in scene.actors.iter().enumerate() {
                if actor.surface.is_some() {
                    continue;
                }
                let Some(asset) = actor_assets[idx].as_ref() else {
                    continue;
                };
                if asset.child_fx.is_empty() {
                    continue;
                }
                let (Some(vb), Some(ib)) = (asset.vertices.as_ref(), asset.indices.as_ref()) else {
                    continue;
                };
                let stride = size_of::<EveVertex>() as u32;
                let offset = 0u32;
                ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
                ctx.IASetIndexBuffer(ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
                for cfx in &asset.child_fx {
                    ctx.OMSetBlendState(
                        if cfx.additive {
                            &studio.states.blend_additive
                        } else {
                            &studio.states.blend_alpha
                        },
                        None,
                        0xFFFF_FFFF,
                    );
                    let obj = ObjectData {
                        world: mat4_hlsl(actor.world),
                        old_world: mat4_hlsl(prev_worlds[idx]),
                        normal_matrix: mat4_hlsl(Mat4::IDENTITY),
                        diffuse: cfx.color,
                        emission: cfx.uv_xform,
                        properties: [
                            if cfx.mask_index.is_some() { 1.0 } else { 0.0 },
                            if cfx.additive { 1.0 } else { 0.0 },
                            cfx.mode as f32,
                            if cfx.mode == 2 {
                                (actor.glow * 0.50).clamp(0.60, 1.55)
                            } else {
                                (actor.glow * 0.22).clamp(0.32, 0.85)
                            },
                        ],
                    };
                    update_cbuffer(ctx, &studio.cb_object, &obj);
                    let t0 = asset
                        .textures
                        .get(cfx.tex_index)
                        .unwrap_or(&studio.eve_shaders.default_white);
                    let t1 = cfx
                        .mask_index
                        .and_then(|m| asset.textures.get(m))
                        .unwrap_or(&studio.eve_shaders.default_white);
                    ctx.PSSetShaderResources(0, Some(&[Some(t0.clone()), Some(t1.clone())]));
                    ctx.DrawIndexed(cfx.index_count, cfx.start_index, 0);
                }
            }

            // ----------------------------------------------------------------
            // PASS 9: Optics Post-Processing (Light Shafts -> TAA -> Bloom -> ACES Grade)
            // ----------------------------------------------------------------
            unbind_srvs(ctx, 16);
            ctx.OMSetDepthStencilState(&studio.states.depth_off, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.IASetInputLayout(None);
            ctx.VSSetShader(&studio.vs_fullscreen, None);
            ctx.PSSetConstantBuffers(
                0,
                Some(&[
                    Some(studio.cb_camera.clone()),
                    None,
                    Some(studio.cb_effects.clone()),
                ]),
            );

            // 9a. Sun Light Shafts (half-res)
            set_viewport(ctx, self.shafts.width as f32, self.shafts.height as f32);
            ctx.OMSetRenderTargets(Some(&[Some(self.shafts.rtv.clone())]), None);
            ctx.PSSetShader(&studio.ps_light_shafts, None);
            ctx.PSSetShaderResources(0, Some(&[Some(self.colour.srv.clone())]));
            ctx.Draw(3, 0);

            // 9b. Catmull-Rom Temporal AA Resolve
            unbind_srvs(ctx, 16);
            set_viewport(ctx, w, h);
            ctx.OMSetRenderTargets(Some(&[Some(shot.resolved.rtv.clone())]), None);
            ctx.PSSetShader(&studio.ps_taa_resolve, None);
            ctx.PSSetShaderResources(
                0,
                Some(&[
                    Some(self.colour.srv.clone()),
                    Some(shot.previous.srv.clone()),
                    Some(self.velocity.srv.clone()),
                    None,
                    Some(self.shafts.srv.clone()),
                ]),
            );
            ctx.Draw(3, 0);

            // 9c. HDR Bloom Pyramid (6-level Karis downsample + additive tent upsample)
            ctx.PSSetShader(&studio.ps_bloom_shrink, None);
            for lvl in 0..self.bloom.len() {
                unbind_srvs(ctx, 16);
                let dst = &self.bloom[lvl];
                let (src_srv, sw, sh) = if lvl == 0 {
                    (&shot.resolved.srv, w, h)
                } else {
                    let prev = &self.bloom[lvl - 1];
                    (&prev.srv, prev.width as f32, prev.height as f32)
                };
                update_cbuffer(
                    ctx,
                    &studio.cb_effects,
                    &EffectsData {
                        step: [1.0 / sw, 1.0 / sh, if lvl == 0 { 1.0 } else { 0.0 }, 0.0],
                    },
                );
                set_viewport(ctx, dst.width as f32, dst.height as f32);
                ctx.OMSetRenderTargets(Some(&[Some(dst.rtv.clone())]), None);
                ctx.PSSetShaderResources(0, Some(&[Some(src_srv.clone())]));
                ctx.Draw(3, 0);
            }

            ctx.OMSetBlendState(&studio.states.blend_additive, None, 0xFFFF_FFFF);
            ctx.PSSetShader(&studio.ps_bloom_expand, None);
            for lvl in (1..self.bloom.len()).rev() {
                unbind_srvs(ctx, 16);
                let src = &self.bloom[lvl];
                let dst = &self.bloom[lvl - 1];
                update_cbuffer(
                    ctx,
                    &studio.cb_effects,
                    &EffectsData {
                        step: [1.0 / src.width as f32, 1.0 / src.height as f32, 0.0, 0.0],
                    },
                );
                set_viewport(ctx, dst.width as f32, dst.height as f32);
                ctx.OMSetRenderTargets(Some(&[Some(dst.rtv.clone())]), None);
                ctx.PSSetShaderResources(0, Some(&[Some(src.srv.clone())]));
                ctx.Draw(3, 0);
            }

            // 9d. ACES Filmic Grade + EVE Anamorphic Lens Flare -> `shot.graded`
            unbind_srvs(ctx, 16);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            set_viewport(ctx, w, h);
            ctx.OMSetRenderTargets(Some(&[Some(shot.graded.rtv.clone())]), None);
            ctx.PSSetShader(&studio.ps_filmic_grade, None);
            ctx.PSSetShaderResources(
                0,
                Some(&[
                    Some(shot.resolved.srv.clone()),
                    None,
                    None,
                    None,
                    Some(self.shafts.srv.clone()),
                    Some(self.bloom[0].srv.clone()),
                    Some(starburst.textures[0].clone()),
                    Some(lens_tex.textures[0].clone()),
                    Some(streak_tex.textures[0].clone()),
                    Some(self.bloom[2].srv.clone()),
                ]),
            );
            ctx.Draw(3, 0);

            // Swap TAA history buffers for next frame
            std::mem::swap(&mut shot.previous, &mut shot.resolved);
            shot.last_vp = vp_unjittered;
            shot.last_actors.clear();
            shot.last_actors.extend(scene.actors.iter().map(|a| a.world));
            shot.frame = shot.frame.wrapping_add(1).max(1);
        }

        Ok(())
    }

    /// Presents `self.current.graded` (optionally cross-fading with `self.outgoing.graded`) to a swap-chain RTV.
    pub fn present(
        &self,
        studio: &Studio,
        target: &ID3D11RenderTargetView,
        out_width: u32,
        out_height: u32,
        mix: f32,
        brightness: f32,
    ) {
        let ctx = &studio.ctx;
        unsafe {
            unbind_srvs(ctx, 16);
            set_viewport(ctx, out_width as f32, out_height as f32);
            ctx.OMSetRenderTargets(Some(&[Some(target.clone())]), None);
            ctx.OMSetDepthStencilState(&studio.states.depth_off, 0);
            ctx.OMSetBlendState(None, None, 0xFFFF_FFFF);
            ctx.IASetInputLayout(None);
            ctx.VSSetShader(&studio.vs_fullscreen, None);
            ctx.PSSetShader(&studio.ps_present, None);
            update_cbuffer(
                ctx,
                &studio.cb_effects,
                &EffectsData {
                    step: [0.0, 0.0, mix.clamp(0.0, 1.0), brightness.clamp(0.0, 1.0)],
                },
            );
            ctx.PSSetConstantBuffers(
                0,
                Some(&[None, None, Some(studio.cb_effects.clone())]),
            );
            ctx.PSSetShaderResources(
                0,
                Some(&[
                    Some(self.current.graded.srv.clone()),
                    Some(self.outgoing.graded.srv.clone()),
                ]),
            );
            ctx.Draw(3, 0);
        }
    }

    /// Renders a shot with 5 TAA warmup frames and writes `self.current.graded` to a PNG file.
    pub fn capture_png(&mut self, studio: &Studio, build: fn(f32) -> Scene, u: f32, out_path: &Path) -> Result<()> {
        self.current.reset();
        for step in 0..5 {
            let t = (u - (4 - step) as f32 * 0.0004).clamp(0.0, 1.0);
            let scene = build(t);
            self.render_scene(studio, &scene, false)?;
        }

        let desc = D3D11_TEXTURE2D_DESC {
            Width: self.width,
            Height: self.height,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R8G8B8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_STAGING,
            BindFlags: 0,
            CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32,
            MiscFlags: 0,
        };
        let mut rgba = vec![0u8; (self.width * self.height * 4) as usize];
        unsafe {
            let mut staging: Option<ID3D11Texture2D> = None;
            studio.device.CreateTexture2D(&desc, None, Some(&mut staging))?;
            let staging = staging.unwrap();
            studio.ctx.CopyResource(&staging, &self.current.graded.texture);
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            studio
                .ctx
                .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))?;
            let row_bytes = (self.width * 4) as usize;
            let src_ptr = mapped.pData as *const u8;
            for y in 0..self.height as usize {
                let src_row = std::slice::from_raw_parts(
                    src_ptr.add(y * mapped.RowPitch as usize),
                    row_bytes,
                );
                rgba[y * row_bytes..(y + 1) * row_bytes].copy_from_slice(src_row);
            }
            studio.ctx.Unmap(&staging, 0);
        }

        if let Some(parent) = out_path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent)?;
            }
        }
        let file = std::fs::File::create(out_path)?;
        let w = std::io::BufWriter::new(file);
        let mut enc = png::Encoder::new(w, self.width, self.height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut writer = enc.write_header()?;
        writer.write_image_data(&rgba)?;
        Ok(())
    }
}

unsafe fn draw_depth_only_actor(studio: &Studio, actor: &Actor, asset: &GpuAsset, is_shadow: bool) {
    let (Some(vb), Some(ib)) = (asset.vertices.as_ref(), asset.indices.as_ref()) else {
        return;
    };
    let ctx = &studio.ctx;
    let obj = ObjectData {
        world: mat4_hlsl(actor.world),
        old_world: mat4_hlsl(actor.world),
        normal_matrix: mat4_hlsl(Mat4::IDENTITY),
        diffuse: [1.0; 4],
        emission: [0.0; 4],
        properties: [0.0; 4],
    };
    update_cbuffer(ctx, &studio.cb_object, &obj);
    unsafe {
        ctx.IASetIndexBuffer(ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
        for sec in &asset.sections {
            if sec.instanced {
                let Some(mounts) = asset.mounts.as_ref() else {
                    continue;
                };
                ctx.IASetInputLayout(&studio.layout_mesh_inst);
                ctx.VSSetShader(
                    if is_shadow {
                        &studio.vs_shadow_inst
                    } else {
                        &studio.vs_depth_inst
                    },
                    None,
                );
                let strides = [size_of::<EveVertex>() as u32, size_of::<MountInstance>() as u32];
                let offsets = [0u32, 0u32];
                ctx.IASetVertexBuffers(
                    0,
                    2,
                    Some([Some(vb.clone()), Some(mounts.clone())].as_ptr()),
                    Some(strides.as_ptr()),
                    Some(offsets.as_ptr()),
                );
                ctx.DrawIndexedInstanced(
                    sec.index_count,
                    sec.instance_count,
                    sec.start_index,
                    0,
                    sec.first_instance,
                );
            } else {
                ctx.IASetInputLayout(&studio.layout_mesh);
                ctx.VSSetShader(
                    if is_shadow {
                        &studio.vs_shadow
                    } else {
                        &studio.vs_depth
                    },
                    None,
                );
                let stride = size_of::<EveVertex>() as u32;
                let offset = 0u32;
                ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
                ctx.DrawIndexed(sec.index_count, sec.start_index, 0);
            }
        }
    }
}

unsafe fn draw_eve_pbr_actor(
    studio: &Studio,
    actor: &Actor,
    prev_world: Mat4,
    asset: &GpuAsset,
    env_srv: &ID3D11ShaderResourceView,
    ssao_srv: &ID3D11ShaderResourceView,
    shadow_srv: &ID3D11ShaderResourceView,
    sh_coeffs: [[f32; 4]; 3],
    screen_size: [f32; 4],
) {
    let (Some(vb), Some(ib)) = (asset.vertices.as_ref(), asset.indices.as_ref()) else {
        return;
    };
    let ctx = &studio.ctx;
    let vs_obj = EveVsPerObject {
        world_rows: mat4_eve_rows(actor.world),
        prev_world_rows: mat4_eve_rows(prev_world),
    };
    update_cbuffer(ctx, &studio.cb_eve_vs_obj, &vs_obj);

    unsafe {
        ctx.IASetIndexBuffer(ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);

        for sec in &asset.sections {
            let Some(shader) = studio.eve_shaders.shaders.get(&sec.shader_kind) else {
                continue;
            };

            // Populate EVE PS CB0 (`PerMaterial`) dynamically from exact `.sm_hi` register map!
            let mut mat_cb = EvePsMaterial::default();
            // Sensible defaults for parameters not explicitly authored in the faction/material
            for (name, &reg) in &shader.cb0_params {
                if reg < mat_cb.regs.len() {
                    if name.ends_with("DiffuseColor") {
                        mat_cb.regs[reg] = [0.45, 0.45, 0.45, 1.0];
                    } else if name.ends_with("FresnelColor") {
                        mat_cb.regs[reg] = [0.22, 0.22, 0.22, 1.0];
                    } else if name.ends_with("Gloss") {
                        mat_cb.regs[reg] = [0.65, 0.0, 0.0, 0.0];
                    } else if name == "GeneralData" {
                        mat_cb.regs[reg] = [1.0, 1.0, 0.0, 0.0];
                    } else if name == "GeneralGlowColor" {
                        mat_cb.regs[reg] = [0.8, 0.9, 1.0, 1.0];
                    }
                }
            }
            for (name, &val) in &sec.params {
                if let Some(&reg) = shader.cb0_params.get(name) {
                    if reg < mat_cb.regs.len() {
                        mat_cb.regs[reg] = val;
                    }
                }
            }
            // Apply actor tint if non-white
            if actor.colour != Vec3::ONE {
                for key in [
                    "Mtl1DiffuseColor",
                    "Mtl2DiffuseColor",
                    "Mtl3DiffuseColor",
                    "Mtl4DiffuseColor",
                ] {
                    if let Some(&reg) = shader.cb0_params.get(key) {
                        if reg < mat_cb.regs.len() {
                            mat_cb.regs[reg][0] *= actor.colour.x;
                            mat_cb.regs[reg][1] *= actor.colour.y;
                            mat_cb.regs[reg][2] *= actor.colour.z;
                        }
                    }
                }
            }
            update_cbuffer(ctx, &studio.cb_eve_ps_mat, &mat_cb);

            // Populate EVE PS CB4 (`PerObject`):
            // c12 = Shipdata (.y = glow/activation), c15..17 = ShLighting[0..2], c26 = ScreenSize!
            let mut ps_obj = EvePsPerObject::default();
            ps_obj.data[12] = [1.0, (actor.glow * sec.glow_scale).max(0.0), 0.0, 0.0];
            ps_obj.data[15] = sh_coeffs[0];
            ps_obj.data[16] = sh_coeffs[1];
            ps_obj.data[17] = sh_coeffs[2];
            ps_obj.data[26] = screen_size;
            update_cbuffer(ctx, &studio.cb_eve_ps_obj, &ps_obj);

            // Bind EVE PS Textures by exact `.sm_hi` slot name!
            let mut srvs: [Option<ID3D11ShaderResourceView>; 16] = Default::default();
            for (tex_name, &slot) in &shader.textures {
                let s = slot as usize;
                if s >= srvs.len() {
                    continue;
                }
                let srv = match tex_name.as_str() {
                    "EveSpaceSceneEnvMap" => env_srv,
                    "SSAOMap" => ssao_srv,
                    "EveSpaceSceneShadowMap" => shadow_srv,
                    _ => sec
                        .texture_slots
                        .get(tex_name)
                        .and_then(|&idx| asset.textures.get(idx))
                        .unwrap_or_else(|| studio.eve_shaders.fallback_for_texture(tex_name)),
                };
                srvs[s] = Some(srv.clone());
            }
            ctx.PSSetShaderResources(0, Some(&srvs));

            ctx.IASetInputLayout(&shader.layout);
            ctx.VSSetShader(&shader.vs, None);
            ctx.PSSetShader(&shader.ps, None);

            if sec.instanced {
                let Some(mounts) = asset.mounts.as_ref() else {
                    continue;
                };
                let strides = [size_of::<EveVertex>() as u32, size_of::<MountInstance>() as u32];
                let offsets = [0u32, 0u32];
                ctx.IASetVertexBuffers(
                    0,
                    2,
                    Some([Some(vb.clone()), Some(mounts.clone())].as_ptr()),
                    Some(strides.as_ptr()),
                    Some(offsets.as_ptr()),
                );
                ctx.DrawIndexedInstanced(
                    sec.index_count,
                    sec.instance_count,
                    sec.start_index,
                    0,
                    sec.first_instance,
                );
            } else {
                let stride = size_of::<EveVertex>() as u32;
                let offset = 0u32;
                ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
                ctx.DrawIndexed(sec.index_count, sec.start_index, 0);
            }
        }
    }
}

unsafe fn draw_planet_actor(
    studio: &Studio,
    scene: &Scene,
    actor: &Actor,
    prev_world: Mat4,
    asset: &GpuAsset,
    surface: &str,
) {
    let (Some(vb), Some(ib)) = (asset.vertices.as_ref(), asset.indices.as_ref()) else {
        return;
    };
    let kind = match surface {
        "terra" => 3.0,
        "gas" => 4.0,
        "cinder" => 5.0,
        "tundra" => 6.0,
        "selene" => 7.0,
        _ => 3.0,
    };
    let has_air = if scene.limb.w > 0.0 && (actor.world.w_axis.truncate() - scene.limb.truncate()).length() < 1.0 {
        1.0
    } else {
        0.0
    };
    let obj = ObjectData {
        world: mat4_hlsl(actor.world),
        old_world: mat4_hlsl(prev_world),
        normal_matrix: mat4_hlsl(Mat4::IDENTITY),
        diffuse: [actor.colour.x, actor.colour.y, actor.colour.z, 1.0],
        emission: [0.0, 0.0, 0.0, actor.glow],
        properties: [0.0, 0.0, kind, has_air],
    };
    update_cbuffer(&studio.ctx, &studio.cb_object, &obj);

    let t0 = studio.assets.get(surface).ok();
    let t1 = match surface {
        "gas" => studio.assets.get("gasramp").ok(),
        "selene" => studio.assets.get("baseprint").ok(),
        _ => None,
    };
    let t2 = match surface {
        "terra" => studio.assets.get("ports").ok(),
        "selene" => studio.assets.get("baselights").ok(),
        _ => None,
    };
    let t3 = Scene::world_detail(surface).and_then(|d| studio.assets.get(d).ok());
    let t4 = if surface == "selene" {
        studio.assets.get("selene2").ok()
    } else {
        None
    };
    let t5 = if surface == "selene" {
        studio.assets.get("polesgrad").ok()
    } else {
        None
    };
    let t6 = studio.assets.get(&scene.refl_sky_key()).ok();

    let def = &studio.eve_shaders.default_black;
    let srvs = [
        Some(t0.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t1.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t2.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t3.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t4.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t5.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
        Some(t6.as_ref().and_then(|a| a.textures.first()).unwrap_or(def).clone()),
    ];
    unsafe {
        studio.ctx.PSSetShaderResources(0, Some(&srvs));
        let stride = size_of::<EveVertex>() as u32;
        let offset = 0u32;
        studio.ctx.IASetVertexBuffers(0, 1, Some(&Some(vb.clone())), Some(&stride), Some(&offset));
        studio.ctx.IASetIndexBuffer(ib, windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32_UINT, 0);
        studio.ctx.DrawIndexed(asset.index_count, 0, 0);
    }
}

unsafe fn set_viewport(ctx: &ID3D11DeviceContext, width: f32, height: f32) {
    let vp = D3D11_VIEWPORT {
        TopLeftX: 0.0,
        TopLeftY: 0.0,
        Width: width,
        Height: height,
        MinDepth: 0.0,
        MaxDepth: 1.0,
    };
    unsafe {
        ctx.RSSetViewports(Some(&[vp]));
    }
}

unsafe fn unbind_srvs(ctx: &ID3D11DeviceContext, count: usize) {
    let nulls: [Option<ID3D11ShaderResourceView>; 16] = Default::default();
    unsafe {
        ctx.PSSetShaderResources(0, Some(&nulls[..count.min(16)]));
    }
}

fn make_mesh_layout(device: &ID3D11Device, bc: &[u8], instanced: bool) -> Result<ID3D11InputLayout> {
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_R8G8B8A8_UINT, DXGI_FORMAT_R32_SINT, DXGI_FORMAT_R32G32_FLOAT,
        DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT,
    };
    let pos_s = CString::new("POSITION")?;
    let blend_s = CString::new("BLENDINDICES")?;
    let tc_s = CString::new("TEXCOORD")?;
    let tan_s = CString::new("TANGENT")?;
    let norm_s = CString::new("NORMAL")?;

    let mut elems = vec![
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(pos_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 0,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(blend_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R8G8B8A8_UINT,
            InputSlot: 0,
            AlignedByteOffset: 12,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 16,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tan_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 24,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
            SemanticIndex: 1,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 40,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(norm_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 48,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
    ];
    if instanced {
        for i in 0..6u32 {
            elems.push(D3D11_INPUT_ELEMENT_DESC {
                SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
                SemanticIndex: 8 + i,
                Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
                InputSlot: 1,
                AlignedByteOffset: i * 16,
                InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
                InstanceDataStepRate: 1,
            });
        }
        elems.push(D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
            SemanticIndex: 14,
            Format: DXGI_FORMAT_R32_SINT,
            InputSlot: 1,
            AlignedByteOffset: 96,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        });
    }
    unsafe {
        let mut layout = None;
        device.CreateInputLayout(&elems, bc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}

fn make_star_layout(device: &ID3D11Device, bc: &[u8]) -> Result<ID3D11InputLayout> {
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32_FLOAT;
    let pos_s = CString::new("POSITION")?;
    let elems = [D3D11_INPUT_ELEMENT_DESC {
        SemanticName: PCSTR(pos_s.as_ptr() as *const u8),
        SemanticIndex: 0,
        Format: DXGI_FORMAT_R32G32B32_FLOAT,
        InputSlot: 0,
        AlignedByteOffset: 0,
        InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
        InstanceDataStepRate: 1,
    }];
    unsafe {
        let mut layout = None;
        device.CreateInputLayout(&elems, bc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}

fn make_beacon_layout(device: &ID3D11Device, bc: &[u8]) -> Result<ID3D11InputLayout> {
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32A32_FLOAT;
    let mount_s = CString::new("MOUNT")?;
    let elems = [0u32, 1, 2].map(|i| D3D11_INPUT_ELEMENT_DESC {
        SemanticName: PCSTR(mount_s.as_ptr() as *const u8),
        SemanticIndex: i,
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        InputSlot: 0,
        AlignedByteOffset: i * 16,
        InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
        InstanceDataStepRate: 1,
    });
    unsafe {
        let mut layout = None;
        device.CreateInputLayout(&elems, bc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}

fn make_trail_layout(device: &ID3D11Device, bc: &[u8]) -> Result<ID3D11InputLayout> {
    use windows::Win32::Graphics::Dxgi::Common::{
        DXGI_FORMAT_R8G8B8A8_UINT, DXGI_FORMAT_R32G32_FLOAT, DXGI_FORMAT_R32G32B32_FLOAT,
        DXGI_FORMAT_R32G32B32A32_FLOAT,
    };
    let pos_s = CString::new("POSITION")?;
    let blend_s = CString::new("BLENDINDICES")?;
    let tc_s = CString::new("TEXCOORD")?;
    let tan_s = CString::new("TANGENT")?;
    let norm_s = CString::new("NORMAL")?;
    let mount_s = CString::new("MOUNT")?;
    let elems = [
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(pos_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 0,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(blend_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R8G8B8A8_UINT,
            InputSlot: 0,
            AlignedByteOffset: 12,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 16,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tan_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 24,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(tc_s.as_ptr() as *const u8),
            SemanticIndex: 1,
            Format: DXGI_FORMAT_R32G32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 40,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(norm_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32_FLOAT,
            InputSlot: 0,
            AlignedByteOffset: 48,
            InputSlotClass: D3D11_INPUT_PER_VERTEX_DATA,
            InstanceDataStepRate: 0,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(mount_s.as_ptr() as *const u8),
            SemanticIndex: 0,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 1,
            AlignedByteOffset: 0,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(mount_s.as_ptr() as *const u8),
            SemanticIndex: 1,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 1,
            AlignedByteOffset: 16,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        },
        D3D11_INPUT_ELEMENT_DESC {
            SemanticName: PCSTR(mount_s.as_ptr() as *const u8),
            SemanticIndex: 2,
            Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
            InputSlot: 1,
            AlignedByteOffset: 32,
            InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
            InstanceDataStepRate: 1,
        },
    ];
    unsafe {
        let mut layout = None;
        device.CreateInputLayout(&elems, bc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}

fn make_panel_layout(device: &ID3D11Device, bc: &[u8]) -> Result<ID3D11InputLayout> {
    use windows::Win32::Graphics::Dxgi::Common::DXGI_FORMAT_R32G32B32A32_FLOAT;
    let mount_s = CString::new("MOUNT")?;
    let elems = [0u32, 1, 2, 3].map(|i| D3D11_INPUT_ELEMENT_DESC {
        SemanticName: PCSTR(mount_s.as_ptr() as *const u8),
        SemanticIndex: i,
        Format: DXGI_FORMAT_R32G32B32A32_FLOAT,
        InputSlot: 0,
        AlignedByteOffset: i * 16,
        InputSlotClass: D3D11_INPUT_PER_INSTANCE_DATA,
        InstanceDataStepRate: 1,
    });
    unsafe {
        let mut layout = None;
        device.CreateInputLayout(&elems, bc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}
