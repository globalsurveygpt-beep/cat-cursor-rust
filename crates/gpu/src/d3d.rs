//! Direct3D 11. Works on every graphics card since 2007, and without one too: then Windows draws on the processor.

use std::cell::RefCell;
use std::ffi::c_void;

use windows::Win32::Foundation::{E_FAIL, HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::IDXGIDevice;
use windows::core::{Interface, PCSTR, Result, s};

use crate::{Area, Job, Tile, Vertex, View, bytes, pack, world};

macro_rules! code {
    ($name:literal) => {
        include_bytes!(concat!(env!("OUT_DIR"), "/", $name))
    };
}

/// Calls something that hands its result over through a pointer.
fn made<T>(f: impl FnOnce(*mut Option<T>) -> Result<()>) -> Result<T> {
    let mut out = None;
    f(&mut out)?;
    out.ok_or_else(|| E_FAIL.into())
}

struct Pipe {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    layout: ID3D11InputLayout,
}

/// A buffer that is written anew for each use, and grows when it has to.
struct Stream {
    kind: D3D11_BIND_FLAG,
    now: RefCell<Option<(ID3D11Buffer, usize)>>,
}

pub struct Gpu {
    device: ID3D11Device,
    context: ID3D11DeviceContext1,
    cat: Pipe,
    spark: Pipe,
    mesh: Pipe,
    blend: ID3D11BlendState,
    raster: ID3D11RasterizerState,
    sampler: ID3D11SamplerState,
    uniforms: Stream,
    prims: Stream,
    who: Stream,
    area: Stream,
    vertices: Stream,
    indices: Stream,
}

/// A picture on the graphics card, for `Job::Mesh`.
pub struct Image {
    texture: ID3D11Texture2D,
    view: ID3D11ShaderResourceView,
    pub size: (u32, u32),
}

impl Gpu {
    /// The graphics card, or Windows' own renderer when there is none.
    pub fn new() -> Result<Self> {
        Self::on(D3D_DRIVER_TYPE_HARDWARE).or_else(|_| Self::on(D3D_DRIVER_TYPE_WARP))
    }
    /// Whether the processor does all the drawing, because there is no graphics card or no driver for it.
    pub fn is_slow(&self) -> bool {
        // SAFETY: plain questions about our own device.
        let who = unsafe { self.device.cast::<IDXGIDevice>().and_then(|d| d.GetAdapter()).and_then(|a| a.GetDesc()) };
        // Microsoft, and its Basic Render Driver.
        who.is_ok_and(|d| (d.VendorId, d.DeviceId) == (0x1414, 0x8C))
    }
    pub fn without_card() -> Result<Self> {
        Self::on(D3D_DRIVER_TYPE_WARP)
    }
    fn on(kind: D3D_DRIVER_TYPE) -> Result<Self> {
        let levels = [D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_10_0];
        let (mut device, mut context) = (None, None);
        // SAFETY: both results live until the call returns.
        unsafe {
            let (flags, version) = (D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION);
            let (none, all) = (HMODULE::default(), Some(&levels[..]));
            D3D11CreateDevice(None, kind, none, flags, all, version, Some(&mut device), None, Some(&mut context))?;
        }
        let device: ID3D11Device = device.ok_or(E_FAIL)?;
        let context: ID3D11DeviceContext1 = context.ok_or(E_FAIL)?.cast()?;

        let (x4, x2) = (DXGI_FORMAT_R32G32B32A32_FLOAT, DXGI_FORMAT_R32G32_FLOAT);
        let row = |name: PCSTR, format: DXGI_FORMAT, at: u32, each: u32| D3D11_INPUT_ELEMENT_DESC {
            SemanticName: name,
            Format: format,
            AlignedByteOffset: at,
            InputSlotClass: if each == 0 { D3D11_INPUT_PER_VERTEX_DATA } else { D3D11_INPUT_PER_INSTANCE_DATA },
            InstanceDataStepRate: each,
            ..Default::default()
        };
        let tile = [row(s!("BOX"), x4, 0, 1), row(s!("LIST"), DXGI_FORMAT_R32G32_UINT, 16, 1)];
        let spark = [row(s!("AB"), x4, 0, 1), row(s!("COLOR"), x4, 16, 1), row(s!("SHAPE"), x4, 32, 1)];
        let vertex =
            [row(s!("POS"), x2, 0, 0), row(s!("UV"), x2, 8, 0), row(s!("COLOR"), DXGI_FORMAT_R8G8B8A8_UNORM, 16, 0)];
        let pipe = |vs: &[u8], ps: &[u8], rows: &[D3D11_INPUT_ELEMENT_DESC]| -> Result<Pipe> {
            // SAFETY: the code comes from the compiler, and the rows describe what the vertex shader reads.
            unsafe {
                Ok(Pipe {
                    vs: made(|p| device.CreateVertexShader(vs, None, Some(p)))?,
                    ps: made(|p| device.CreatePixelShader(ps, None, Some(p)))?,
                    layout: made(|p| device.CreateInputLayout(rows, vs, Some(p)))?,
                })
            }
        };
        let over = D3D11_RENDER_TARGET_BLEND_DESC {
            BlendEnable: true.into(),
            SrcBlend: D3D11_BLEND_ONE,
            DestBlend: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOp: D3D11_BLEND_OP_ADD,
            SrcBlendAlpha: D3D11_BLEND_ONE,
            DestBlendAlpha: D3D11_BLEND_INV_SRC_ALPHA,
            BlendOpAlpha: D3D11_BLEND_OP_ADD,
            RenderTargetWriteMask: D3D11_COLOR_WRITE_ENABLE_ALL.0 as u8,
        };
        let blend = D3D11_BLEND_DESC { RenderTarget: [over; 8], ..Default::default() };
        let raster = D3D11_RASTERIZER_DESC {
            FillMode: D3D11_FILL_SOLID,
            CullMode: D3D11_CULL_NONE,
            ScissorEnable: true.into(),
            ..Default::default()
        };
        let sampler = D3D11_SAMPLER_DESC {
            Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            ..Default::default()
        };
        let stream = |kind| Stream { kind, now: RefCell::new(None) };
        let plain = || stream(D3D11_BIND_CONSTANT_BUFFER);
        // SAFETY: the descriptions live until the calls return.
        unsafe {
            Ok(Self {
                cat: pipe(code!("cat_vs"), code!("cat_fs"), &tile)?,
                spark: pipe(code!("spark_vs"), code!("spark_fs"), &spark)?,
                mesh: pipe(code!("mesh_vs"), code!("mesh_fs"), &vertex)?,
                blend: made(|p| device.CreateBlendState(&blend, Some(p)))?,
                raster: made(|p| device.CreateRasterizerState(&raster, Some(p)))?,
                sampler: made(|p| device.CreateSamplerState(&sampler, Some(p)))?,
                uniforms: plain(),
                prims: plain(),
                who: plain(),
                area: plain(),
                vertices: stream(D3D11_BIND_VERTEX_BUFFER),
                indices: stream(D3D11_BIND_INDEX_BUFFER),
                device,
                context,
            })
        }
    }

    pub const fn device(&self) -> &ID3D11Device {
        &self.device
    }

    /// An empty picture. Its content is RGBA, premultiplied.
    pub fn image(&self, w: u32, h: u32) -> Result<Image> {
        let texture = self.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_SHADER_RESOURCE)?;
        // SAFETY: the texture was made for this.
        let view = unsafe { made(|p| self.device.CreateShaderResourceView(&texture, None, Some(p)))? };
        Ok(Image { texture, view, size: (w, h) })
    }
    fn texture(&self, w: u32, h: u32, format: DXGI_FORMAT, bind: D3D11_BIND_FLAG) -> Result<ID3D11Texture2D> {
        let how = D3D11_TEXTURE2D_DESC {
            Width: w.max(1),
            Height: h.max(1),
            MipLevels: 1,
            ArraySize: 1,
            Format: format,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: bind.0 as u32,
            ..Default::default()
        };
        // SAFETY: the description lives until the call returns.
        unsafe { made(|p| self.device.CreateTexture2D(&how, None, Some(p))) }
    }
    /// Writes a part of a picture. `data` holds its rows without gaps.
    pub fn write(&self, to: &Image, part: Area, data: &[u8]) {
        let (w, h) = to.size;
        assert!(part == part.both(Area::new(0, 0, w as i32, h as i32)) && data.len() == (part.w * part.h * 4) as usize);
        if part.is_empty() {
            return;
        }
        let (left, top) = (part.x as u32, part.y as u32);
        let (right, bottom) = (left + part.w as u32, top + part.h as u32);
        let to_box = D3D11_BOX { left, top, front: 0, right, bottom, back: 1 };
        // SAFETY: the size was checked just now.
        unsafe {
            let from = data.as_ptr().cast::<c_void>();
            self.context.UpdateSubresource(&to.texture, 0, Some(&to_box), from, part.w as u32 * 4, 0);
        }
    }

    /// Draws into a part of a texture. With `clear`, the part is emptied first, with this premultiplied colour.
    pub fn draw(&self, to: &ID3D11Texture2D, part: Area, clear: Option<[f32; 4]>, jobs: &[Job<'_>]) -> Result<()> {
        let c = &self.context;
        let whole = Area::new(0, 0, part.w, part.h);
        // SAFETY: everything that is bound belongs to this device and stays alive until it is unbound at the end.
        unsafe {
            let view: ID3D11RenderTargetView = made(|p| self.device.CreateRenderTargetView(to, None, Some(p)))?;
            if let Some(colour) = clear {
                c.ClearView(&view, &colour, Some(&[rect(part)]));
            }
            c.OMSetRenderTargets(Some(&[Some(view)]), None);
            c.OMSetBlendState(&self.blend, None, u32::MAX);
            c.RSSetState(&self.raster);
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            let mut done = Ok(());
            for job in jobs {
                done = self.job(job, part, whole);
                if done.is_err() {
                    break;
                }
            }
            c.OMSetRenderTargets(None, None);
            c.PSSetShaderResources(0, Some(&[None]));
            done
        }
    }

    unsafe fn job(&self, job: &Job<'_>, part: Area, whole: Area) -> Result<()> {
        let c = &self.context;
        let scissor = |a: Area| rect(Area { x: a.x + part.x, y: a.y + part.y, ..a });
        let window = |a: Area| D3D11_VIEWPORT {
            TopLeftX: (a.x + part.x) as f32,
            TopLeftY: (a.y + part.y) as f32,
            Width: a.w as f32,
            Height: a.h as f32,
            MaxDepth: 1.0,
            ..Default::default()
        };
        let size = [whole.w as f32, whole.h as f32, 0.0, 0.0];
        // SAFETY: see `draw`. Every buffer is as large as what is written into it.
        unsafe {
            match job {
                Job::Cat { rig, view } => {
                    let clip = view.area.both(whole);
                    let mut p = pack(rig, view);
                    if clip.is_empty() || p.tiles.is_empty() {
                        return Ok(());
                    }
                    // Pixels are counted from the corner of the texture, not of the part.
                    p.uniforms[16][0] += part.x as f32;
                    p.uniforms[16][1] += part.y as f32;
                    let uniforms = self.uniforms.fill(self, bytes(&p.uniforms))?;
                    let prims = self.prims.fill_to(self, bytes(&rig.prims), 80 * cat_core::rig::MAX_PRIMS)?;
                    let who = self.who.fill(self, &p.who)?;
                    let area = self.area.fill(self, bytes(&size))?;
                    let common = [Some(uniforms), Some(prims), Some(who), Some(area)];
                    c.VSSetConstantBuffers(0, Some(&common));
                    c.PSSetConstantBuffers(0, Some(&common));
                    c.RSSetViewports(Some(&[window(whole)]));
                    c.RSSetScissorRects(Some(&[scissor(clip)]));
                    self.squares(&self.cat, bytes(&p.tiles), size_of::<Tile>(), p.tiles.len())
                }
                Job::Sparks { list, view } => {
                    let View { area, .. } = *view;
                    let clip = area.both(whole);
                    if clip.is_empty() || list.is_empty() {
                        return Ok(());
                    }
                    let shown = self.area.fill(self, bytes(&world(view)))?;
                    c.VSSetConstantBuffers(3, Some(&[Some(shown)]));
                    c.RSSetViewports(Some(&[window(area)]));
                    c.RSSetScissorRects(Some(&[scissor(clip)]));
                    self.squares(&self.spark, bytes(list), size_of_val(&list[0]), list.len())
                }
                Job::Mesh { image, vertices, indices, clip } => {
                    let clip = clip.both(whole);
                    let last = indices.iter().max();
                    if clip.is_empty() || last.is_none_or(|i| *i as usize >= vertices.len()) {
                        return Ok(());
                    }
                    let area = self.area.fill(self, bytes(&size))?;
                    c.VSSetConstantBuffers(3, Some(&[Some(area)]));
                    c.RSSetViewports(Some(&[window(whole)]));
                    c.RSSetScissorRects(Some(&[scissor(clip)]));
                    c.PSSetShaderResources(0, Some(&[Some(image.view.clone())]));
                    let indices_now = self.indices.fill(self, bytes(indices))?;
                    c.IASetIndexBuffer(&indices_now, DXGI_FORMAT_R32_UINT, 0);
                    c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
                    self.bind(&self.mesh, bytes(vertices), size_of::<Vertex>())?;
                    c.DrawIndexed(indices.len() as u32, 0, 0);
                    Ok(())
                }
            }
        }
    }

    unsafe fn bind(&self, pipe: &Pipe, data: &[u8], stride: usize) -> Result<()> {
        let c = &self.context;
        // SAFETY: see `draw`.
        unsafe {
            c.VSSetShader(&pipe.vs, None);
            c.PSSetShader(&pipe.ps, None);
            c.IASetInputLayout(&pipe.layout);
            let (buffer, stride, offset) = (Some(self.vertices.fill(self, data)?), stride as u32, 0);
            c.IASetVertexBuffers(0, 1, Some(&buffer), Some(&stride), Some(&offset));
        }
        Ok(())
    }
    unsafe fn squares(&self, pipe: &Pipe, data: &[u8], stride: usize, n: usize) -> Result<()> {
        // SAFETY: see `draw`.
        unsafe {
            self.bind(pipe, data, stride)?;
            self.context.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLESTRIP);
            self.context.DrawInstanced(4, n as u32, 0, 0);
        }
        Ok(())
    }

    /// Draws a picture and reads it back: RGBA, premultiplied. Slow, only for tests and stills.
    pub fn read(&self, w: u32, h: u32, jobs: &[Job<'_>]) -> Result<Vec<u8>> {
        let to = self.texture(w, h, DXGI_FORMAT_R8G8B8A8_UNORM, D3D11_BIND_RENDER_TARGET)?;
        self.draw(&to, Area::new(0, 0, w as i32, h as i32), Some([0.0; 4]), jobs)?;
        // SAFETY: the copy is as large as the picture, and it is only read while it is mapped.
        unsafe {
            let mut how = D3D11_TEXTURE2D_DESC::default();
            to.GetDesc(&mut how);
            (how.Usage, how.BindFlags) = (D3D11_USAGE_STAGING, 0);
            how.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let copy: ID3D11Texture2D = made(|p| self.device.CreateTexture2D(&how, None, Some(p)))?;
            self.context.CopyResource(&copy, &to);
            let mut at = D3D11_MAPPED_SUBRESOURCE::default();
            self.context.Map(&copy, 0, D3D11_MAP_READ, 0, Some(&mut at))?;
            let row = |y: usize| {
                let from = at.pData.cast::<u8>().add(y * at.RowPitch as usize);
                std::slice::from_raw_parts(from, w as usize * 4)
            };
            let out = (0..h as usize).flat_map(row).copied().collect();
            self.context.Unmap(&copy, 0);
            Ok(out)
        }
    }
}

impl Stream {
    fn fill(&self, gpu: &Gpu, data: &[u8]) -> Result<ID3D11Buffer> {
        self.fill_to(gpu, data, data.len())
    }
    /// A buffer of at least `size` bytes that begins with `data`.
    fn fill_to(&self, gpu: &Gpu, data: &[u8], size: usize) -> Result<ID3D11Buffer> {
        let mut now = self.now.borrow_mut();
        let size = size.max(data.len());
        if now.as_ref().is_none_or(|(_, room)| *room < size) {
            let room = size.next_multiple_of(if self.kind == D3D11_BIND_CONSTANT_BUFFER { 16 } else { 4096 });
            let how = D3D11_BUFFER_DESC {
                ByteWidth: room as u32,
                Usage: D3D11_USAGE_DYNAMIC,
                BindFlags: self.kind.0 as u32,
                CPUAccessFlags: D3D11_CPU_ACCESS_WRITE.0 as u32,
                ..Default::default()
            };
            // SAFETY: the description lives until the call returns.
            *now = Some((unsafe { made(|p| gpu.device.CreateBuffer(&how, None, Some(p)))? }, room));
        }
        let (buffer, _) = now.as_ref().ok_or(E_FAIL)?;
        // SAFETY: the buffer has room for all of it.
        unsafe {
            let mut at = D3D11_MAPPED_SUBRESOURCE::default();
            gpu.context.Map(buffer, 0, D3D11_MAP_WRITE_DISCARD, 0, Some(&mut at))?;
            std::ptr::copy_nonoverlapping(data.as_ptr(), at.pData.cast(), data.len());
            gpu.context.Unmap(buffer, 0);
        }
        Ok(buffer.clone())
    }
}

const fn rect(a: Area) -> RECT {
    RECT { left: a.x, top: a.y, right: a.x + a.w, bottom: a.y + a.h }
}
