use anyhow::{Context, Result};
use bytemuck::{Pod, Zeroable, cast_slice};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_FLAG, D3D11_BIND_INDEX_BUFFER, D3D11_BIND_VERTEX_BUFFER, D3D11_BUFFER_DESC,
    D3D11_SUBRESOURCE_DATA, D3D11_USAGE_IMMUTABLE, ID3D11Buffer, ID3D11Device,
    ID3D11ShaderResourceView,
};

use crate::eve::EveInstall;
use crate::eve::dds::{upload_dds, upload_png};
use crate::eve::gr2::parse_gr2;
use crate::eve::sof::{
    ChildFxSection, DisplaySet, EveVertex, SOF_ROOT, SofSection, build_sof_hull,
    lookup_eve_resource, lookup_hull_spec, resolve_hull_spec,
};

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
pub struct StarPointVertex {
    pub pos: [f32; 3],
}

pub struct GpuAsset {
    pub vertices: Option<ID3D11Buffer>,
    pub indices: Option<ID3D11Buffer>,
    pub index_count: u32,
    pub vertex_count: u32,
    pub mounts: Option<ID3D11Buffer>,
    pub sections: Vec<SofSection>,
    pub beacons: Option<ID3D11Buffer>,
    pub beacon_count: u32,
    pub thruster_count: u32,
    pub projectors: Option<ID3D11Buffer>,
    pub displays: Vec<DisplaySet>,
    pub child_fx: Vec<ChildFxSection>,
    pub textures: Vec<ID3D11ShaderResourceView>,
}

// D3D11 COM pointers (`ID3D11Device`, immutable `ID3D11Buffer`, `ID3D11ShaderResourceView`) are
// thread-safe for creation and read-only binding across threads in Direct3D 11!
unsafe impl Send for GpuAsset {}
unsafe impl Sync for GpuAsset {}

fn create_immutable_buffer<T: Pod>(
    device: &ID3D11Device,
    data: &[T],
    bind: D3D11_BIND_FLAG,
) -> Result<ID3D11Buffer> {
    let bytes: &[u8] = cast_slice(data);
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: bytes.len() as u32,
        Usage: D3D11_USAGE_IMMUTABLE,
        BindFlags: bind.0 as u32,
        CPUAccessFlags: 0,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    let init = D3D11_SUBRESOURCE_DATA {
        pSysMem: bytes.as_ptr() as *const _,
        SysMemPitch: 0,
        SysMemSlicePitch: 0,
    };
    unsafe {
        let mut buf: Option<ID3D11Buffer> = None;
        device.CreateBuffer(&desc, Some(&init), Some(&mut buf))?;
        Ok(buf.unwrap())
    }
}

/// Thread-safe on-demand GPU asset cache that reads EVERY model & texture directly from `EveInstall`.
pub struct AssetStore {
    device: ID3D11Device,
    install: Arc<EveInstall>,
    cache: Mutex<HashMap<String, Arc<GpuAsset>>>,
}

unsafe impl Send for AssetStore {}
unsafe impl Sync for AssetStore {}

impl AssetStore {
    pub fn new(device: ID3D11Device, install: Arc<EveInstall>) -> Self {
        Self {
            device,
            install,
            cache: Mutex::new(HashMap::new()),
        }
    }

    pub fn get(&self, id: &str) -> Result<Arc<GpuAsset>> {
        if let Some(existing) = self.cache.lock().unwrap().get(id).cloned() {
            return Ok(existing);
        }
        let loaded = Arc::new(self.load_uncached(id)?);
        let mut guard = self.cache.lock().unwrap();
        Ok(guard
            .entry(id.to_string())
            .or_insert_with(|| loaded.clone())
            .clone())
    }

    pub fn preload_keys(&self, keys: &[String]) {
        for k in keys {
            if !self.cache.lock().unwrap().contains_key(k) {
                let _ = self.get(k);
            }
        }
    }

    pub fn retain(&self, keep: &HashSet<String>) {
        let mut guard = self.cache.lock().unwrap();
        guard.retain(|k, _| keep.contains(k));
    }

    fn load_uncached(&self, id: &str) -> Result<GpuAsset> {
        if let Some((hull, faction)) = resolve_hull_spec(id) {
            let fac_path = format!("{SOF_ROOT}factions/{faction}.black");
            let chosen = if self.install.exists(&fac_path) {
                faction
            } else {
                let base = id.split_once('@').map(|(b, _)| b).unwrap_or(id);
                lookup_hull_spec(base).map(|(_, f)| f).unwrap_or(faction)
            };
            return self.load_sof_hull(hull, chosen);
        }

        let res_path = lookup_eve_resource(id)
            .with_context(|| format!("Unknown EVE asset key '{id}'"))?;

        match id {
            "systems" => {
                let raw = self.install.read_bytes(res_path)?;
                let mesh = parse_gr2(&raw)?;
                let stars: Vec<StarPointVertex> = mesh
                    .positions
                    .iter()
                    .map(|&pos| StarPointVertex { pos })
                    .collect();
                let count = stars.len() as u32;
                let vb = create_immutable_buffer(&self.device, &stars, D3D11_BIND_VERTEX_BUFFER)?;
                Ok(GpuAsset {
                    vertices: Some(vb),
                    indices: None,
                    index_count: count,
                    vertex_count: count,
                    mounts: None,
                    sections: Vec::new(),
                    beacons: None,
                    beacon_count: 0,
                    thruster_count: 0,
                    projectors: None,
                    displays: Vec::new(),
                    child_fx: Vec::new(),
                    textures: Vec::new(),
                })
            }
            "sphere" | "wake" => {
                let raw = self.install.read_bytes(res_path)?;
                let mesh = parse_gr2(&raw)?;
                let verts: Vec<EveVertex> = (0..mesh.positions.len())
                    .map(|i| {
                        let p = mesh.positions[i];
                        let n = glam::Vec3::from(p).normalize_or_zero().to_array();
                        EveVertex {
                            position: p,
                            blend_indices: [0; 4],
                            uv0: mesh.uv0[i],
                            tangent: mesh.tangents[i],
                            uv1: mesh.uv1[i],
                            normal: n,
                        }
                    })
                    .collect();

                let indices: Vec<u32> = if id == "wake" {
                    // Retain the camera-facing strip of every trail segment
                    let mut out = Vec::with_capacity(mesh.indices.len());
                    for tri in mesh.indices.chunks_exact(3) {
                        let y0 = mesh.positions[tri[0] as usize][1];
                        let y1 = mesh.positions[tri[1] as usize][1];
                        let y2 = mesh.positions[tri[2] as usize][1];
                        if y0 >= 0.0 && y1 >= 0.0 && y2 >= 0.0 {
                            out.extend_from_slice(tri);
                        }
                    }
                    out
                } else {
                    mesh.indices
                };

                let vb = create_immutable_buffer(&self.device, &verts, D3D11_BIND_VERTEX_BUFFER)?;
                let ib = create_immutable_buffer(&self.device, &indices, D3D11_BIND_INDEX_BUFFER)?;
                Ok(GpuAsset {
                    vertices: Some(vb),
                    indices: Some(ib),
                    index_count: indices.len() as u32,
                    vertex_count: verts.len() as u32,
                    mounts: None,
                    sections: Vec::new(),
                    beacons: None,
                    beacon_count: 0,
                    thruster_count: 0,
                    projectors: None,
                    displays: Vec::new(),
                    child_fx: Vec::new(),
                    textures: Vec::new(),
                })
            }
            _ => {
                let raw = self.install.read_bytes(res_path)?;
                let srv = if res_path.ends_with(".png") {
                    upload_png(&self.device, &raw, true)?
                } else {
                    // Cubemaps: *_cube.dds are BC6H HDR linear; *_cube_refl.dds are DXT3 sRGB!
                    let is_srgb = matches!(id, "baseprint" | "baselights" | "gas" | "projection")
                        || id.ends_with("_refl");
                    upload_dds(&self.device, &raw, is_srgb)
                        .with_context(|| format!("Uploading EVE texture {id} ({res_path})"))?
                };
                Ok(GpuAsset {
                    vertices: None,
                    indices: None,
                    index_count: 0,
                    vertex_count: 0,
                    mounts: None,
                    sections: Vec::new(),
                    beacons: None,
                    beacon_count: 0,
                    thruster_count: 0,
                    projectors: None,
                    displays: Vec::new(),
                    child_fx: Vec::new(),
                    textures: vec![srv],
                })
            }
        }
    }

    fn load_sof_hull(&self, hull: &str, faction: &str) -> Result<GpuAsset> {
        let data = build_sof_hull(&self.install, hull, faction)?;
        let vertices = if !data.vertices.is_empty() {
            Some(create_immutable_buffer(
                &self.device,
                &data.vertices,
                D3D11_BIND_VERTEX_BUFFER,
            )?)
        } else {
            None
        };
        let indices = if !data.indices.is_empty() {
            Some(create_immutable_buffer(
                &self.device,
                &data.indices,
                D3D11_BIND_INDEX_BUFFER,
            )?)
        } else {
            None
        };
        let mounts = if !data.mounts.is_empty() {
            Some(create_immutable_buffer(
                &self.device,
                &data.mounts,
                D3D11_BIND_VERTEX_BUFFER,
            )?)
        } else {
            None
        };
        let beacons = if !data.beacons.is_empty() {
            Some(create_immutable_buffer(
                &self.device,
                &data.beacons,
                D3D11_BIND_VERTEX_BUFFER,
            )?)
        } else {
            None
        };
        let projectors = if !data.projectors.is_empty() {
            Some(create_immutable_buffer(
                &self.device,
                &data.projectors,
                D3D11_BIND_VERTEX_BUFFER,
            )?)
        } else {
            None
        };

        let mut textures = Vec::with_capacity(data.textures.len());
        for tref in &data.textures {
            let raw = self.install.read_bytes(&tref.res_path)?;
            let srv = upload_dds(&self.device, &raw, tref.srgb)
                .with_context(|| format!("Uploading SOF texture {}", tref.res_path))?;
            textures.push(srv);
        }

        Ok(GpuAsset {
            vertices,
            indices,
            index_count: data.indices.len() as u32,
            vertex_count: data.vertices.len() as u32,
            mounts,
            sections: data.sections,
            beacons,
            beacon_count: data.beacons.len() as u32,
            thruster_count: data.thruster_count,
            projectors,
            displays: data.displays,
            child_fx: data.child_fx,
            textures,
        })
    }
}
