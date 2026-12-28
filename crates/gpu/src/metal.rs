//! Metal.

use std::ffi::c_void;
use std::ptr::NonNull;

use objc2::rc::Retained;
use objc2::runtime::ProtocolObject;
use objc2_foundation::NSString;
use objc2_metal::*;

use crate::{Area, Job, Vertex, bytes, pack, world};

type Of<T> = Retained<ProtocolObject<T>>;
pub type Texture = ProtocolObject<dyn MTLTexture>;

/// The parts of the source, in order.
const SOURCE: &str = concat!(
    include_str!("shaders/metal.h"),
    include_str!("shaders/cat.shader"),
    include_str!("shaders/spark.shader"),
    include_str!("shaders/entry.metal")
);

pub struct Gpu {
    device: Of<dyn MTLDevice>,
    queue: Of<dyn MTLCommandQueue>,
    cat: Of<dyn MTLRenderPipelineState>,
    spark: Of<dyn MTLRenderPipelineState>,
    mesh: Of<dyn MTLRenderPipelineState>,
    sampler: Of<dyn MTLSamplerState>,
}

/// A picture on the graphics card, for `Job::Mesh`.
pub struct Image {
    texture: Of<dyn MTLTexture>,
    pub size: (u32, u32),
}

type Encoder = ProtocolObject<dyn MTLRenderCommandEncoder>;

/// Where a shader reads something: `buffer(0)`, `buffer(1)`...
#[derive(Clone, Copy)]
enum At {
    Vertex(usize),
    Fragment(usize),
}

impl Gpu {
    /// Every Mac has a graphics card.
    pub const fn is_slow(&self) -> bool {
        false
    }
    pub fn new() -> Result<Self, String> {
        let device = MTLCreateSystemDefaultDevice().ok_or("Metal is not available on this Mac")?;
        let queue = device.newCommandQueue().ok_or("no command queue")?;
        let library = device.newLibraryWithSource_options_error(&NSString::from_str(SOURCE), None);
        let library = library.map_err(|e| format!("Shader: {e}"))?;
        let pipe = |vs: &str, fs: &str| {
            let how = MTLRenderPipelineDescriptor::new();
            how.setVertexFunction(library.newFunctionWithName(&NSString::from_str(vs)).as_deref());
            how.setFragmentFunction(library.newFunctionWithName(&NSString::from_str(fs)).as_deref());
            // SAFETY: there is always a first attachment.
            let c = unsafe { how.colorAttachments().objectAtIndexedSubscript(0) };
            c.setPixelFormat(MTLPixelFormat::BGRA8Unorm);
            c.setBlendingEnabled(true);
            c.setSourceRGBBlendFactor(MTLBlendFactor::One);
            c.setSourceAlphaBlendFactor(MTLBlendFactor::One);
            c.setDestinationRGBBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            c.setDestinationAlphaBlendFactor(MTLBlendFactor::OneMinusSourceAlpha);
            device.newRenderPipelineStateWithDescriptor_error(&how).map_err(|e| format!("Shader {fs}: {e}"))
        };
        let how = MTLSamplerDescriptor::new();
        how.setMinFilter(MTLSamplerMinMagFilter::Linear);
        how.setMagFilter(MTLSamplerMinMagFilter::Linear);
        Ok(Self {
            cat: pipe("cat_vs", "cat_fs")?,
            spark: pipe("spark_vs", "spark_fs")?,
            mesh: pipe("mesh_vs", "mesh_fs")?,
            sampler: device.newSamplerStateWithDescriptor(&how).ok_or("no sampler")?,
            queue,
            device,
        })
    }

    pub fn device(&self) -> &ProtocolObject<dyn MTLDevice> {
        &self.device
    }

    fn texture(&self, w: u32, h: u32, format: MTLPixelFormat, use_for: MTLTextureUsage) -> Option<Of<dyn MTLTexture>> {
        // SAFETY: a plain description of a picture.
        let how = unsafe {
            MTLTextureDescriptor::texture2DDescriptorWithPixelFormat_width_height_mipmapped(
                format,
                w.max(1) as usize,
                h.max(1) as usize,
                false,
            )
        };
        how.setUsage(use_for);
        let shared = self.device.hasUnifiedMemory();
        how.setStorageMode(if shared { MTLStorageMode::Shared } else { MTLStorageMode::Managed });
        self.device.newTextureWithDescriptor(&how)
    }
    /// An empty picture. Its content is RGBA, premultiplied.
    pub fn image(&self, w: u32, h: u32) -> Result<Image, String> {
        let made = self.texture(w, h, MTLPixelFormat::RGBA8Unorm, MTLTextureUsage::ShaderRead);
        Ok(Image { texture: made.ok_or("no room for a picture")?, size: (w, h) })
    }
    /// Writes a part of a picture. `data` holds its rows without gaps.
    pub fn write(&self, to: &Image, part: Area, data: &[u8]) {
        let (w, h) = to.size;
        assert!(part == part.both(Area::new(0, 0, w as i32, h as i32)) && data.len() == (part.w * part.h * 4) as usize);
        if part.is_empty() {
            return;
        }
        // SAFETY: the size was checked just now.
        unsafe {
            let from = NonNull::from(data).cast::<c_void>();
            to.texture.replaceRegion_mipmapLevel_withBytes_bytesPerRow(region(part), 0, from, part.w as usize * 4);
        }
    }

    /// Draws into a texture, and hands over the orders for that. They still have to be committed. With `clear`, the
    /// texture is emptied first, with this premultiplied colour.
    pub fn draw(&self, to: &Texture, clear: Option<[f64; 4]>, jobs: &[Job<'_>]) -> Option<Of<dyn MTLCommandBuffer>> {
        let pass = MTLRenderPassDescriptor::new();
        // SAFETY: there is always a first attachment.
        let c = unsafe { pass.colorAttachments().objectAtIndexedSubscript(0) };
        c.setTexture(Some(to));
        c.setLoadAction(if clear.is_some() { MTLLoadAction::Clear } else { MTLLoadAction::Load });
        c.setStoreAction(MTLStoreAction::Store);
        let [red, green, blue, alpha] = clear.unwrap_or_default();
        c.setClearColor(MTLClearColor { red, green, blue, alpha });
        let orders = self.queue.commandBuffer()?;
        let e = orders.renderCommandEncoderWithDescriptor(&pass)?;
        let whole = Area::new(0, 0, to.width() as i32, to.height() as i32);
        for job in jobs {
            self.job(&e, job, whole);
        }
        e.endEncoding();
        Some(orders)
    }

    fn job(&self, e: &Encoder, job: &Job<'_>, whole: Area) {
        let size = [whole.w as f32, whole.h as f32, 0.0, 0.0];
        let strip = MTLPrimitiveType::TriangleStrip;
        match job {
            Job::Cat { rig, view } => {
                let clip = view.area.both(whole);
                let p = pack(rig, view);
                if clip.is_empty() || p.tiles.is_empty() {
                    return;
                }
                frame(e, whole, clip);
                e.setRenderPipelineState(&self.cat);
                self.pass(e, At::Vertex(0), bytes(&p.tiles));
                self.pass(e, At::Vertex(1), bytes(&size));
                self.pass(e, At::Fragment(0), bytes(&p.uniforms));
                self.pass(e, At::Fragment(1), bytes(&rig.prims));
                self.pass(e, At::Fragment(2), &p.who);
                // SAFETY: the shaders read what was passed on just now, and there is one tile for each square.
                unsafe { e.drawPrimitives_vertexStart_vertexCount_instanceCount(strip, 0, 4, p.tiles.len()) };
            }
            Job::Sparks { list, view } => {
                let clip = view.area.both(whole);
                if clip.is_empty() || list.is_empty() {
                    return;
                }
                frame(e, view.area, clip);
                e.setRenderPipelineState(&self.spark);
                self.pass(e, At::Vertex(0), bytes(list));
                self.pass(e, At::Vertex(1), bytes(&world(view)));
                // SAFETY: as above.
                unsafe { e.drawPrimitives_vertexStart_vertexCount_instanceCount(strip, 0, 4, list.len()) };
            }
            Job::Mesh { image, vertices, indices, clip } => {
                let clip = clip.both(whole);
                if clip.is_empty() || indices.iter().max().is_none_or(|i| *i as usize >= vertices.len()) {
                    return;
                }
                let Some(order) = self.buffer(bytes(indices)) else { return };
                frame(e, whole, clip);
                e.setRenderPipelineState(&self.mesh);
                self.pass(e, At::Vertex(0), bytes::<Vertex>(vertices));
                self.pass(e, At::Vertex(1), bytes(&size));
                let (triangles, four) = (MTLPrimitiveType::Triangle, MTLIndexType::UInt32);
                // SAFETY: no index is too large, and the buffer holds all of them.
                unsafe {
                    e.setFragmentTexture_atIndex(Some(&image.texture), 0);
                    e.setFragmentSamplerState_atIndex(Some(&self.sampler), 0);
                    e.drawIndexedPrimitives_indexCount_indexType_indexBuffer_indexBufferOffset(
                        triangles,
                        indices.len(),
                        four,
                        &order,
                        0,
                    );
                }
            }
        }
    }

    fn buffer(&self, data: &[u8]) -> Option<Of<dyn MTLBuffer>> {
        let from = NonNull::from(data).cast::<c_void>();
        let how = MTLResourceOptions::StorageModeShared;
        // SAFETY: the bytes are copied before the call returns.
        unsafe { self.device.newBufferWithBytes_length_options(from, data.len(), how) }
    }
    /// Hands bytes to a shader. Metal takes up to 4 KB directly.
    fn pass(&self, e: &Encoder, at: At, data: &[u8]) {
        let from = NonNull::from(data).cast::<c_void>();
        // SAFETY: the bytes are copied before the calls return, and Metal keeps the buffer.
        unsafe {
            match at {
                At::Vertex(i) if data.len() <= 4096 => e.setVertexBytes_length_atIndex(from, data.len(), i),
                At::Fragment(i) if data.len() <= 4096 => e.setFragmentBytes_length_atIndex(from, data.len(), i),
                At::Vertex(i) => e.setVertexBuffer_offset_atIndex(self.buffer(data).as_deref(), 0, i),
                At::Fragment(i) => e.setFragmentBuffer_offset_atIndex(self.buffer(data).as_deref(), 0, i),
            }
        }
    }

    /// Draws a picture and reads it back: RGBA, premultiplied. Slow, only for tests and stills.
    pub fn read(&self, w: u32, h: u32, jobs: &[Job<'_>]) -> Result<Vec<u8>, String> {
        let to = self.texture(w, h, MTLPixelFormat::BGRA8Unorm, MTLTextureUsage::RenderTarget).ok_or("no texture")?;
        let orders = self.draw(&to, Some([0.0; 4]), jobs).ok_or("no command buffer")?;
        if !self.device.hasUnifiedMemory() {
            let copy = orders.blitCommandEncoder().ok_or("no encoder")?;
            copy.synchronizeResource(ProtocolObject::from_ref(&*to));
            copy.endEncoding();
        }
        orders.commit();
        orders.waitUntilCompleted();
        let mut out = vec![0; w as usize * h as usize * 4];
        // SAFETY: there is room for the whole picture.
        unsafe {
            let (room, all) = (NonNull::from(&mut out[..]).cast::<c_void>(), Area::new(0, 0, w as i32, h as i32));
            to.getBytes_bytesPerRow_fromRegion_mipmapLevel(room, w as usize * 4, region(all), 0);
        }
        out.as_chunks_mut::<4>().0.iter_mut().for_each(|p| p.swap(0, 2));
        Ok(out)
    }
}

/// Where the shader's world is, and what of it may be drawn on.
fn frame(e: &Encoder, world: Area, clip: Area) {
    e.setViewport(MTLViewport {
        originX: world.x.into(),
        originY: world.y.into(),
        width: world.w.into(),
        height: world.h.into(),
        znear: 0.0,
        zfar: 1.0,
    });
    let (x, y) = (clip.x as usize, clip.y as usize);
    e.setScissorRect(MTLScissorRect { x, y, width: clip.w as usize, height: clip.h as usize });
}
fn region(a: Area) -> MTLRegion {
    MTLRegion {
        origin: MTLOrigin { x: a.x as usize, y: a.y as usize, z: 0 },
        size: MTLSize { width: a.w as usize, height: a.h as usize, depth: 1 },
    }
}
