pub mod assets;
pub mod eve_shaders;
pub mod renderer;

use anyhow::{Result, bail};
use std::ffi::CString;
use std::mem::size_of;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_SRV_DIMENSION_TEXTURE2D,
    ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_BIND_CONSTANT_BUFFER, D3D11_BIND_DEPTH_STENCIL, D3D11_BIND_RENDER_TARGET,
    D3D11_BIND_SHADER_RESOURCE, D3D11_BLEND_DESC, D3D11_BLEND_INV_SRC_ALPHA, D3D11_BLEND_ONE,
    D3D11_BLEND_OP_ADD, D3D11_BLEND_SRC_ALPHA, D3D11_BUFFER_DESC, D3D11_COLOR_WRITE_ENABLE_ALL,
    D3D11_COMPARISON_ALWAYS, D3D11_COMPARISON_GREATER_EQUAL, D3D11_COMPARISON_LESS_EQUAL,
    D3D11_CPU_ACCESS_WRITE, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_CULL_NONE,
    D3D11_DEPTH_STENCIL_DESC, D3D11_DEPTH_STENCIL_VIEW_DESC, D3D11_DEPTH_WRITE_MASK_ALL,
    D3D11_DEPTH_WRITE_MASK_ZERO, D3D11_DSV_DIMENSION_TEXTURE2D, D3D11_FILL_SOLID,
    D3D11_FILTER_ANISOTROPIC, D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT,
    D3D11_FILTER_MIN_MAG_MIP_LINEAR, D3D11_MAP_WRITE_DISCARD, D3D11_MAPPED_SUBRESOURCE,
    D3D11_RASTERIZER_DESC, D3D11_RENDER_TARGET_BLEND_DESC, D3D11_SAMPLER_DESC,
    D3D11_SDK_VERSION, D3D11_SHADER_RESOURCE_VIEW_DESC,
    D3D11_TEXTURE_ADDRESS_CLAMP, D3D11_TEXTURE_ADDRESS_WRAP, D3D11_TEXTURE2D_DESC,
    D3D11_USAGE_DEFAULT, D3D11_USAGE_DYNAMIC, D3D11CreateDevice, ID3D11BlendState, ID3D11Buffer,
    ID3D11DepthStencilState, ID3D11DepthStencilView, ID3D11Device, ID3D11DeviceContext,
    ID3D11PixelShader, ID3D11RasterizerState, ID3D11RenderTargetView, ID3D11SamplerState,
    ID3D11ShaderResourceView, ID3D11Texture2D, ID3D11VertexShader,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_IGNORE, DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_D32_FLOAT,
    DXGI_FORMAT_R32_FLOAT, DXGI_FORMAT_R32_TYPELESS, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    DXGI_MWA_NO_ALT_ENTER, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_EFFECT_FLIP_DISCARD, DXGI_USAGE_RENDER_TARGET_OUTPUT, IDXGIDevice, IDXGIFactory2,
    IDXGISwapChain1,
};
use windows::core::{Interface, PCSTR};

pub struct RenderTarget {
    pub width: u32,
    pub height: u32,
    pub texture: ID3D11Texture2D,
    pub rtv: ID3D11RenderTargetView,
    pub srv: ID3D11ShaderResourceView,
}

impl RenderTarget {
    pub fn new(device: &ID3D11Device, width: u32, height: u32, format: DXGI_FORMAT) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width.max(1),
            Height: height.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        unsafe {
            let mut tex: Option<ID3D11Texture2D> = None;
            device.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let texture = tex.unwrap();
            let mut rtv: Option<ID3D11RenderTargetView> = None;
            device.CreateRenderTargetView(&texture, None, Some(&mut rtv))?;
            let mut srv: Option<ID3D11ShaderResourceView> = None;
            device.CreateShaderResourceView(&texture, None, Some(&mut srv))?;
            Ok(Self {
                width: width.max(1),
                height: height.max(1),
                texture,
                rtv: rtv.unwrap(),
                srv: srv.unwrap(),
            })
        }
    }
}

pub struct DepthTarget {
    pub dsv: ID3D11DepthStencilView,
    pub srv: ID3D11ShaderResourceView,
}

impl DepthTarget {
    pub fn new(device: &ID3D11Device, width: u32, height: u32) -> Result<Self> {
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width.max(1),
            Height: height.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_R32_TYPELESS,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: (D3D11_BIND_DEPTH_STENCIL.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        };
        let mut dsv_desc = D3D11_DEPTH_STENCIL_VIEW_DESC {
            Format: DXGI_FORMAT_D32_FLOAT,
            ViewDimension: D3D11_DSV_DIMENSION_TEXTURE2D,
            Flags: 0,
            ..Default::default()
        };
        dsv_desc.Anonymous.Texture2D.MipSlice = 0;

        let mut srv_desc = D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: DXGI_FORMAT_R32_FLOAT,
            ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
            ..Default::default()
        };
        srv_desc.Anonymous.Texture2D.MostDetailedMip = 0;
        srv_desc.Anonymous.Texture2D.MipLevels = 1;

        unsafe {
            let mut tex: Option<ID3D11Texture2D> = None;
            device.CreateTexture2D(&desc, None, Some(&mut tex))?;
            let tex = tex.unwrap();
            let mut dsv: Option<ID3D11DepthStencilView> = None;
            device.CreateDepthStencilView(&tex, Some(&dsv_desc), Some(&mut dsv))?;
            let mut srv: Option<ID3D11ShaderResourceView> = None;
            device.CreateShaderResourceView(&tex, Some(&srv_desc), Some(&mut srv))?;
            Ok(Self {
                dsv: dsv.unwrap(),
                srv: srv.unwrap(),
            })
        }
    }
}

pub fn create_d3d11_device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
    let mut device: Option<ID3D11Device> = None;
    let mut context: Option<ID3D11DeviceContext> = None;
    let mut out_level = D3D_FEATURE_LEVEL(0);

    unsafe {
        let hr = D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            None,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&levels),
            D3D11_SDK_VERSION,
            Some(&mut device),
            Some(&mut out_level),
            Some(&mut context),
        );
        if hr.is_err() {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_WARP,
                None,
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                Some(&mut out_level),
                Some(&mut context),
            )?;
        }
        let device = device.unwrap();
        let context = context.unwrap();
        context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        Ok((device, context))
    }
}

pub fn create_swap_chain(
    device: &ID3D11Device,
    hwnd: HWND,
    width: u32,
    height: u32,
) -> Result<(IDXGISwapChain1, ID3D11RenderTargetView)> {
    unsafe {
        let dxgi_dev: IDXGIDevice = device.cast()?;
        let adapter = dxgi_dev.GetAdapter()?;
        let factory: IDXGIFactory2 = adapter.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width.max(1),
            Height: height.max(1),
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_DISCARD,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            Flags: 0,
        };
        let chain = factory.CreateSwapChainForHwnd(device, hwnd, &desc, None, None)?;
        let _ = factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER);
        let back: ID3D11Texture2D = chain.GetBuffer(0)?;
        let mut rtv: Option<ID3D11RenderTargetView> = None;
        device.CreateRenderTargetView(&back, None, Some(&mut rtv))?;
        Ok((chain, rtv.unwrap()))
    }
}

pub fn compile_hlsl(source: &str, entry: &str, target: &str) -> Result<Vec<u8>> {
    let entry_c = CString::new(entry)?;
    let target_c = CString::new(target)?;
    let name_c = CString::new("shaders.hlsl")?;
    unsafe {
        let mut code: Option<ID3DBlob> = None;
        let mut err: Option<ID3DBlob> = None;
        let res = D3DCompile(
            source.as_ptr() as *const _,
            source.len(),
            PCSTR(name_c.as_ptr() as *const u8),
            None,
            None,
            PCSTR(entry_c.as_ptr() as *const u8),
            PCSTR(target_c.as_ptr() as *const u8),
            1 << 15, // D3DCOMPILE_OPTIMIZATION_LEVEL3
            0,
            &mut code,
            Some(&mut err),
        );
        if let Err(e) = res {
            let msg = err
                .map(|b| {
                    let slice = std::slice::from_raw_parts(
                        b.GetBufferPointer() as *const u8,
                        b.GetBufferSize(),
                    );
                    String::from_utf8_lossy(slice).into_owned()
                })
                .unwrap_or_else(|| e.to_string());
            bail!("HLSL compile error ({entry} / {target}):\n{msg}");
        }
        let blob = code.unwrap();
        let bytes = std::slice::from_raw_parts(
            blob.GetBufferPointer() as *const u8,
            blob.GetBufferSize(),
        );
        Ok(bytes.to_vec())
    }
}

pub fn create_vs(device: &ID3D11Device, bytecode: &[u8]) -> Result<ID3D11VertexShader> {
    unsafe {
        let mut vs: Option<ID3D11VertexShader> = None;
        device.CreateVertexShader(bytecode, None, Some(&mut vs))?;
        Ok(vs.unwrap())
    }
}

pub fn create_ps(device: &ID3D11Device, bytecode: &[u8]) -> Result<ID3D11PixelShader> {
    unsafe {
        let mut ps: Option<ID3D11PixelShader> = None;
        device.CreatePixelShader(bytecode, None, Some(&mut ps))?;
        Ok(ps.unwrap())
    }
}

pub fn create_cbuffer<T>(device: &ID3D11Device) -> Result<ID3D11Buffer> {
    let byte_width = ((size_of::<T>() + 15) & !15) as u32;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: byte_width,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    unsafe {
        let mut buf: Option<ID3D11Buffer> = None;
        device.CreateBuffer(&desc, None, Some(&mut buf))?;
        Ok(buf.unwrap())
    }
}

pub fn update_cbuffer<T: Copy>(ctx: &ID3D11DeviceContext, buf: &ID3D11Buffer, val: &T) {
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        if ctx
            .Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
            .is_ok()
        {
            std::ptr::copy_nonoverlapping(val as *const T, mapped.pData as *mut T, 1);
            ctx.Unmap(buf, 0);
        }
    }
}

pub fn create_dynamic_vbuffer<T>(device: &ID3D11Device, max_count: usize) -> Result<ID3D11Buffer> {
    let byte_width = (size_of::<T>() * max_count.max(1)) as u32;
    let desc = D3D11_BUFFER_DESC {
        ByteWidth: byte_width,
        Usage: D3D11_USAGE_DYNAMIC,
        BindFlags: windows::Win32::Graphics::Direct3D11::D3D11_BIND_VERTEX_BUFFER.0 as u32,
        CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
        MiscFlags: 0,
        StructureByteStride: 0,
    };
    unsafe {
        let mut buf: Option<ID3D11Buffer> = None;
        device.CreateBuffer(&desc, None, Some(&mut buf))?;
        Ok(buf.unwrap())
    }
}

pub fn upload_dynamic_slice<T: Copy>(ctx: &ID3D11DeviceContext, buf: &ID3D11Buffer, slice: &[T]) {
    if slice.is_empty() {
        return;
    }
    unsafe {
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        if ctx
            .Map(buf, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut mapped))
            .is_ok()
        {
            std::ptr::copy_nonoverlapping(slice.as_ptr(), mapped.pData as *mut T, slice.len());
            ctx.Unmap(buf, 0);
        }
    }
}

pub struct CommonStates {
    pub linear_clamp: ID3D11SamplerState,
    pub linear_wrap: ID3D11SamplerState,
    pub aniso_wrap: ID3D11SamplerState,
    pub shadow_cmp: ID3D11SamplerState,
    pub depth_reverse: ID3D11DepthStencilState,
    pub depth_reverse_readonly: ID3D11DepthStencilState,
    pub depth_off: ID3D11DepthStencilState,
    pub depth_standard: ID3D11DepthStencilState,
    pub blend_additive: ID3D11BlendState,
    #[allow(dead_code)]
    pub blend_alpha: ID3D11BlendState,
    pub raster_cull_none: ID3D11RasterizerState,
}

impl CommonStates {
    pub fn new(device: &ID3D11Device) -> Result<Self> {
        unsafe {
            let make_sampler = |desc: D3D11_SAMPLER_DESC| -> Result<ID3D11SamplerState> {
                let mut s = None;
                device.CreateSamplerState(&desc, Some(&mut s))?;
                Ok(s.unwrap())
            };
            let linear_clamp = make_sampler(D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                MaxLOD: f32::MAX,
                ..Default::default()
            })?;
            let linear_wrap = make_sampler(D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MaxLOD: f32::MAX,
                ..Default::default()
            })?;
            let aniso_wrap = make_sampler(D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_ANISOTROPIC,
                AddressU: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressV: D3D11_TEXTURE_ADDRESS_WRAP,
                AddressW: D3D11_TEXTURE_ADDRESS_WRAP,
                MipLODBias: -0.35,
                MaxAnisotropy: 8,
                MaxLOD: f32::MAX,
                ..Default::default()
            })?;
            let shadow_cmp = make_sampler(D3D11_SAMPLER_DESC {
                Filter: D3D11_FILTER_COMPARISON_MIN_MAG_LINEAR_MIP_POINT,
                AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
                AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
                ComparisonFunc: D3D11_COMPARISON_LESS_EQUAL,
                MaxLOD: f32::MAX,
                ..Default::default()
            })?;

            let make_ds = |enable: bool, write: bool, func| -> Result<ID3D11DepthStencilState> {
                let mut d = None;
                device.CreateDepthStencilState(
                    &D3D11_DEPTH_STENCIL_DESC {
                        DepthEnable: enable.into(),
                        DepthWriteMask: if write {
                            D3D11_DEPTH_WRITE_MASK_ALL
                        } else {
                            D3D11_DEPTH_WRITE_MASK_ZERO
                        },
                        DepthFunc: func,
                        ..Default::default()
                    },
                    Some(&mut d),
                )?;
                Ok(d.unwrap())
            };
            let depth_reverse = make_ds(true, true, D3D11_COMPARISON_GREATER_EQUAL)?;
            let depth_reverse_readonly = make_ds(true, false, D3D11_COMPARISON_GREATER_EQUAL)?;
            let depth_off = make_ds(false, false, D3D11_COMPARISON_ALWAYS)?;
            let depth_standard = make_ds(true, true, D3D11_COMPARISON_LESS_EQUAL)?;

            let make_blend = |src, dst| -> Result<ID3D11BlendState> {
                let mut b = None;
                let mut desc = D3D11_BLEND_DESC::default();
                desc.RenderTarget[0] = D3D11_RENDER_TARGET_BLEND_DESC {
                    BlendEnable: true.into(),
                    SrcBlend: src,
                    DestBlend: dst,
                    BlendOp: D3D11_BLEND_OP_ADD,
                    SrcBlendAlpha: D3D11_BLEND_ONE,
                    DestBlendAlpha: D3D11_BLEND_ONE,
                    BlendOpAlpha: D3D11_BLEND_OP_ADD,
                    RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
                };
                device.CreateBlendState(&desc, Some(&mut b))?;
                Ok(b.unwrap())
            };
            let blend_additive = make_blend(D3D11_BLEND_ONE, D3D11_BLEND_ONE)?;
            let blend_alpha = make_blend(D3D11_BLEND_SRC_ALPHA, D3D11_BLEND_INV_SRC_ALPHA)?;

            let mut raster = None;
            device.CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut raster),
            )?;

            Ok(Self {
                linear_clamp,
                linear_wrap,
                aniso_wrap,
                shadow_cmp,
                depth_reverse,
                depth_reverse_readonly,
                depth_off,
                depth_standard,
                blend_additive,
                blend_alpha,
                raster_cull_none: raster.unwrap(),
            })
        }
    }
}
