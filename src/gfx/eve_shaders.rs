use anyhow::{Context, Result};
use std::collections::HashMap;
use std::ffi::CString;
use windows::Win32::Graphics::Direct3D11::{
    D3D11_INPUT_ELEMENT_DESC, D3D11_INPUT_PER_INSTANCE_DATA, D3D11_INPUT_PER_VERTEX_DATA,
    ID3D11Device, ID3D11InputLayout, ID3D11PixelShader, ID3D11ShaderResourceView,
    ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_FORMAT_R8G8B8A8_UINT, DXGI_FORMAT_R32_SINT, DXGI_FORMAT_R32G32_FLOAT,
    DXGI_FORMAT_R32G32B32_FLOAT, DXGI_FORMAT_R32G32B32A32_FLOAT,
};
use windows::core::PCSTR;

use crate::eve::EveInstall;
use crate::eve::dds::upload_rgba8;
use crate::eve::sm_hi::SmHiFile;
use crate::eve::sof::EveShaderKind;
use crate::gfx::{create_ps, create_vs};

/// Real EVE Online compiled DX11 PBR shader loaded directly from the user's EVE install (`.sm_hi`).
pub struct EveCompiledShader {
    pub vs: ID3D11VertexShader,
    pub ps: ID3D11PixelShader,
    pub layout: ID3D11InputLayout,
    pub cb0_params: HashMap<String, usize>,
    pub textures: HashMap<String, u32>,
    #[allow(dead_code)]
    pub instanced: bool,
}

/// Exact EVE Online V5 Vertex Shader `CB1` (`PerFrame`, 32 float4s).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EveVsPerFrame {
    pub data: [[f32; 4]; 32],
}

impl Default for EveVsPerFrame {
    fn default() -> Self {
        Self {
            data: [[0.0; 4]; 32],
        }
    }
}

/// Exact EVE Online V5 Vertex Shader `CB3` (`PerObject`, 8 float4s = World + PrevWorld rows).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EveVsPerObject {
    pub world_rows: [[f32; 4]; 4],
    pub prev_world_rows: [[f32; 4]; 4],
}

/// Exact EVE Online V5 Pixel Shader `CB0` (`PerMaterial`, up to 48 float4s dynamically populated by name).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EvePsMaterial {
    pub regs: [[f32; 4]; 48],
}

impl Default for EvePsMaterial {
    fn default() -> Self {
        Self {
            regs: [[0.0; 4]; 48],
        }
    }
}

/// Exact EVE Online V5 Pixel Shader `CB2` (`PerFrame`, 24 float4s).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EvePsPerFrame {
    pub data: [[f32; 4]; 24],
}

impl Default for EvePsPerFrame {
    fn default() -> Self {
        Self {
            data: [[0.0; 4]; 24],
        }
    }
}

/// Exact EVE Online V5 Pixel Shader `CB4` (`PerObject`, 28 float4s).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct EvePsPerObject {
    pub data: [[f32; 4]; 28],
}

impl Default for EvePsPerObject {
    fn default() -> Self {
        Self {
            data: [[0.0; 4]; 28],
        }
    }
}

/// Holds ALL real EVE Online V5 PBR shaders loaded straight from `<eve_path>\ResFiles\...sm_hi`!
pub struct EveShaderLibrary {
    pub shaders: HashMap<EveShaderKind, EveCompiledShader>,
    pub default_white: ID3D11ShaderResourceView,
    pub default_black: ID3D11ShaderResourceView,
    pub default_normal: ID3D11ShaderResourceView,
    pub default_detail: ID3D11ShaderResourceView,
    pub default_mid_gray: ID3D11ShaderResourceView,
}

impl EveShaderLibrary {
    pub fn load(device: &ID3D11Device, install: &EveInstall) -> Result<Self> {
        let mut shaders = HashMap::new();
        let all_kinds = [
            EveShaderKind::QuadV5,
            EveShaderKind::QuadDetailV5,
            EveShaderKind::QuadHeatV5,
            EveShaderKind::QuadHeatDetailV5,
            EveShaderKind::QuadGlassV5,
            EveShaderKind::QuadSailsV5,
            EveShaderKind::QuadInstancedV5,
        ];

        for kind in all_kinds {
            let path = kind.res_path();
            let raw = install
                .read_bytes(path)
                .with_context(|| format!("Missing EVE PBR shader {path}"))?;
            let sm = SmHiFile::parse(raw).with_context(|| format!("Parsing {path}"))?;

            let instanced = kind == EveShaderKind::QuadInstancedV5;
            let overrides: &[(&str, &str)] = if instanced {
                &[
                    ("BINDLESS_RENDERING", "BINDLESS_RENDERING_DISABLED"),
                    ("SPACE_OBJECT_CLIPPING", "SOC_DISABLED"),
                    ("SPACE_OBJECT_PPT_ENABLED", "SOPPT_DISABLED"),
                    ("SPACE_OBJECT_TRANSPARENCY", "SOT_OPAQUE"),
                    ("SPACE_OBJECT_INSTANCED_ATTACHMENT", "SOIA_ENABLED"),
                ]
            } else {
                &[]
            };
            let entry = sm
                .find_permutation(overrides)
                .with_context(|| format!("No matching permutation in {path}"))?;
            let pass = sm
                .extract_main_pass(entry)
                .with_context(|| format!("Extracting Main pass from {path}"))?;

            let vs = create_vs(device, &pass.vs_dxbc)?;
            let ps = create_ps(device, &pass.ps_dxbc)?;
            let layout = create_eve_input_layout(device, &pass.vs_dxbc, instanced)?;

            shaders.insert(
                kind,
                EveCompiledShader {
                    vs,
                    ps,
                    layout,
                    cb0_params: pass.cb0_params,
                    textures: pass.textures,
                    instanced,
                },
            );
        }

        let default_white = upload_rgba8(device, 1, 1, &[255, 255, 255, 255], false)?;
        let default_black = upload_rgba8(device, 1, 1, &[0, 0, 0, 0], false)?;
        let default_normal = upload_rgba8(device, 1, 1, &[128, 128, 255, 255], false)?;
        let default_detail = upload_rgba8(device, 1, 1, &[128, 128, 128, 0], false)?;
        let default_mid_gray = upload_rgba8(device, 1, 1, &[128, 128, 128, 255], false)?;

        Ok(Self {
            shaders,
            default_white,
            default_black,
            default_normal,
            default_detail,
            default_mid_gray,
        })
    }

    pub fn fallback_for_texture(&self, tex_name: &str) -> &ID3D11ShaderResourceView {
        match tex_name {
            "NormalMap" => &self.default_normal,
            "Detail1Map" | "Detail2Map" | "Detail3Map" => &self.default_detail,
            "GlowMap" | "PaintMaskMap" | "DirtMap" | "MaterialMap" => &self.default_black,
            "RoughnessMap" | "DustNoiseMap" => &self.default_mid_gray,
            _ => &self.default_white,
        }
    }
}

fn create_eve_input_layout(
    device: &ID3D11Device,
    vs_dxbc: &[u8],
    instanced: bool,
) -> Result<ID3D11InputLayout> {
    let pos_s = CString::new("POSITION")?;
    let blend_s = CString::new("BLENDINDICES")?;
    let tc_s = CString::new("TEXCOORD")?;
    let tan_s = CString::new("TANGENT")?;

    // Matches `EveVertex` (52 bytes, slot 0) + optional `MountInstance` (100 bytes, slot 1)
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
        let mut layout: Option<ID3D11InputLayout> = None;
        device.CreateInputLayout(&elems, vs_dxbc, Some(&mut layout))?;
        Ok(layout.unwrap())
    }
}
