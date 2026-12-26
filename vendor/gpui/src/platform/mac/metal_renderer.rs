use super::metal_atlas::MetalAtlas;
use crate::{
    AtlasTextureId, Background, Bounds, ContentMask, Corners, DevicePixels, GraphicsMemory,
    GraphicsPurpose, GraphicsTexture, MonochromeSprite, PaintSurface, Path, Point,
    PolychromeSprite, PrimitiveBatch, Quad, ScaledPixels, Scene, Shadow, Size, Underline, point,
    size,
};
use anyhow::Result;
use block::ConcreteBlock;
use cocoa::{
    base::{NO, YES},
    foundation::{NSSize, NSUInteger},
    quartzcore::AutoresizingMask,
};

use core_foundation::base::TCFType;
use core_video::{
    metal_texture::CVMetalTextureGetTexture, metal_texture_cache::CVMetalTextureCache,
    pixel_buffer::kCVPixelFormatType_420YpCbCr8BiPlanarFullRange,
};
use foreign_types::{ForeignType, ForeignTypeRef};
use metal::{
    CAMetalLayer, CommandQueue, MTLGPUFamily, MTLPixelFormat, MTLResourceOptions, NSRange,
    RenderPassColorAttachmentDescriptorRef,
};
use objc::{self, msg_send, sel, sel_impl};
use parking_lot::Mutex;

use std::{
    cell::Cell,
    ffi::c_void,
    mem, ptr,
    sync::Arc,
    time::{Duration, Instant},
};

// Exported to metal
pub(crate) type PointF = crate::Point<f32>;

#[cfg(not(feature = "runtime_shaders"))]
const SHADERS_METALLIB: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/shaders.metallib"));
#[cfg(feature = "runtime_shaders")]
const SHADERS_SOURCE_FILE: &str = include_str!(concat!(env!("OUT_DIR"), "/stitched_shaders.metal"));
// Use 4x MSAA, all devices support it.
// https://developer.apple.com/documentation/metal/mtldevice/1433355-supportstexturesamplecount
const PATH_SAMPLE_COUNT: u32 = 4;
/// Flux patch (memory): the path textures ([`PathAtlas`]) grow in steps of this many device pixels…
const PATH_ATLAS_STEP: u32 = 256;
/// …and shrink to what a batch needs once no batch has used more than half of them for this long.
const PATH_ATLAS_SHRINK_AFTER: Duration = Duration::from_secs(10);
/// Flux patch (memory, 2026-12-18): a window that has drawn no frame for this long keeps only the
/// drawable on screen; one that has drawn only now and then (a blinking cursor) keeps two
/// ([`MetalRenderer::release_idle_drawables`]).
const SPARE_DRAWABLES_AFTER: Duration = Duration::from_secs(10);
/// Flux patch (memory): frames closer than this come back to back (an animation, scrolling) and
/// may need all of the layer's drawables.
const BACK_TO_BACK: Duration = Duration::from_millis(100);

pub type Context = Arc<Mutex<InstanceBufferPool>>;
pub type Renderer = MetalRenderer;

pub unsafe fn new_renderer(
    context: self::Context,
    _native_window: *mut c_void,
    _native_view: *mut c_void,
    _bounds: crate::Size<f32>,
    _transparent: bool,
) -> Renderer {
    MetalRenderer::new(context)
}

pub(crate) struct InstanceBufferPool {
    buffer_size: usize,
    buffers: Vec<metal::Buffer>,
    /// Flux patch (memory report): the bytes of the buffers alive — in the pool and in frames.
    live_bytes: usize,
}

impl Default for InstanceBufferPool {
    fn default() -> Self {
        Self {
            buffer_size: 2 * 1024 * 1024,
            buffers: Vec::new(),
            live_bytes: 0,
        }
    }
}

pub(crate) struct InstanceBuffer {
    metal_buffer: metal::Buffer,
    size: usize,
}

impl InstanceBufferPool {
    pub(crate) fn reset(&mut self, buffer_size: usize) {
        self.live_bytes -= self.buffers.len() * self.buffer_size;
        self.buffer_size = buffer_size;
        self.buffers.clear();
    }

    pub(crate) fn acquire(&mut self, device: &metal::Device) -> InstanceBuffer {
        let buffer = self.buffers.pop().unwrap_or_else(|| {
            self.live_bytes += self.buffer_size;
            device.new_buffer(
                self.buffer_size as u64,
                MTLResourceOptions::StorageModeManaged,
            )
        });
        InstanceBuffer {
            metal_buffer: buffer,
            size: self.buffer_size,
        }
    }

    pub(crate) fn release(&mut self, buffer: InstanceBuffer) {
        if buffer.size == self.buffer_size {
            self.buffers.push(buffer.metal_buffer)
        } else {
            self.live_bytes -= buffer.size;
        }
    }
}

pub(crate) struct MetalRenderer {
    device: metal::Device,
    layer: metal::MetalLayer,
    presents_with_transaction: bool,
    command_queue: CommandQueue,
    paths_rasterization_pipeline_state: metal::RenderPipelineState,
    path_sprites_pipeline_state: metal::RenderPipelineState,
    shadows_pipeline_state: metal::RenderPipelineState,
    quads_pipeline_state: metal::RenderPipelineState,
    erase_pipeline_state: metal::RenderPipelineState,
    underlines_pipeline_state: metal::RenderPipelineState,
    monochrome_sprites_pipeline_state: metal::RenderPipelineState,
    polychrome_sprites_pipeline_state: metal::RenderPipelineState,
    surfaces_pipeline_state: metal::RenderPipelineState,
    unit_vertices: metal::Buffer,
    #[allow(clippy::arc_with_non_send_sync)]
    instance_buffer_pool: Arc<Mutex<InstanceBufferPool>>,
    sprite_atlas: Arc<MetalAtlas>,
    core_video_texture_cache: core_video::metal_texture_cache::CVMetalTextureCache,
    /// Flux patch (memory): replaces the window-sized `path_intermediate_texture` and
    /// `path_intermediate_msaa_texture`.
    path_atlas: PathAtlas,
    path_sample_count: u32,
    /// Flux patch (memory report): the layer's drawables drawn into since the last resize — the
    /// layer keeps up to `maximumDrawableCount` of them —, and the frames presented.
    drawables: Vec<SeenDrawable>,
    frames_presented: u64,
    /// Flux patch (memory): when the last frame was drawn, when the last one that came right after
    /// another ([`BACK_TO_BACK`]) was, and the texture of the drawable drawn last — the one on
    /// screen.
    last_frame: Option<Instant>,
    last_back_to_back: Option<Instant>,
    last_drawable: usize,
}

/// Flux patch (memory report): a drawable of the layer, told apart by its texture (the layer
/// reuses its drawables).
struct SeenDrawable {
    texture: usize,
    memory: GraphicsTexture,
}

/// Flux patch (memory, 2026-12-17): the textures paths are rasterized into (4× MSAA, resolved into
/// `texture`) before they are copied into the frame. gpui 0.2.2 kept both the size of the window —
/// ~160 MB for a 1800×1130 window at 2×, 130 MB of it the MSAA texture — while Flux's paths (an
/// agent composer's context ring, the git gutter's wedges, the git graph, the diff's connectors, an
/// Automations canvas's edges) cover a small part of it. The textures now cover a batch's region of
/// the frame (`origin` is where it starts): they grow to fit a larger one, in steps of
/// [`PATH_ATLAS_STEP`] and at most the frame, and shrink once no batch has used more than half of
/// them for [`PATH_ATLAS_SHRINK_AFTER`]. On Apple GPUs the MSAA texture is memoryless: it lives in
/// tile memory for the one pass that clears it and resolves it into `texture`, and takes no memory.
struct PathAtlas {
    texture: Option<metal::Texture>,
    msaa_texture: Option<metal::Texture>,
    memoryless_msaa: bool,
    /// When a batch last used more than half of the textures (or they were made).
    last_large_use: Instant,
}

/// Flux patch (memory): what [`MetalRenderer::draw_paths_to_intermediate`] did with a batch.
enum PathsPass {
    /// The paths cover no pixel of the frame: nothing to copy.
    Empty,
    /// Rasterized into the [`PathAtlas`], which starts at this region's origin.
    Drawn(Bounds<DevicePixels>),
    /// The instance buffer is full: the frame is drawn again with a larger one.
    Failed,
}

#[repr(C)]
pub struct PathRasterizationVertex {
    pub xy_position: Point<ScaledPixels>,
    pub st_position: Point<f32>,
    pub color: Background,
    pub bounds: Bounds<ScaledPixels>,
}

impl MetalRenderer {
    pub fn new(instance_buffer_pool: Arc<Mutex<InstanceBufferPool>>) -> Self {
        // Prefer low‐power integrated GPUs on Intel Mac. On Apple
        // Silicon, there is only ever one GPU, so this is equivalent to
        // `metal::Device::system_default()`.
        let mut devices = metal::Device::all();
        devices.sort_by_key(|device| (device.is_removable(), device.is_low_power()));
        let Some(device) = devices.pop() else {
            log::error!("unable to access a compatible graphics device");
            std::process::exit(1);
        };

        let layer = metal::MetalLayer::new();
        layer.set_device(&device);
        layer.set_pixel_format(MTLPixelFormat::BGRA8Unorm);
        layer.set_opaque(false);
        layer.set_maximum_drawable_count(3);
        unsafe {
            let _: () = msg_send![&*layer, setAllowsNextDrawableTimeout: NO];
            let _: () = msg_send![&*layer, setNeedsDisplayOnBoundsChange: YES];
            let _: () = msg_send![
                &*layer,
                setAutoresizingMask: AutoresizingMask::WIDTH_SIZABLE
                    | AutoresizingMask::HEIGHT_SIZABLE
            ];
        }
        #[cfg(feature = "runtime_shaders")]
        let library = device
            .new_library_with_source(&SHADERS_SOURCE_FILE, &metal::CompileOptions::new())
            .expect("error building metal library");
        #[cfg(not(feature = "runtime_shaders"))]
        let library = device
            .new_library_with_data(SHADERS_METALLIB)
            .expect("error building metal library");

        fn to_float2_bits(point: PointF) -> u64 {
            let mut output = point.y.to_bits() as u64;
            output <<= 32;
            output |= point.x.to_bits() as u64;
            output
        }

        let unit_vertices = [
            to_float2_bits(point(0., 0.)),
            to_float2_bits(point(1., 0.)),
            to_float2_bits(point(0., 1.)),
            to_float2_bits(point(0., 1.)),
            to_float2_bits(point(1., 0.)),
            to_float2_bits(point(1., 1.)),
        ];
        let unit_vertices = device.new_buffer_with_data(
            unit_vertices.as_ptr() as *const c_void,
            mem::size_of_val(&unit_vertices) as u64,
            MTLResourceOptions::StorageModeManaged,
        );

        let paths_rasterization_pipeline_state = build_path_rasterization_pipeline_state(
            &device,
            &library,
            "paths_rasterization",
            "path_rasterization_vertex",
            "path_rasterization_fragment",
            MTLPixelFormat::BGRA8Unorm,
            PATH_SAMPLE_COUNT,
        );
        let path_sprites_pipeline_state = build_path_sprite_pipeline_state(
            &device,
            &library,
            "path_sprites",
            "path_sprite_vertex",
            "path_sprite_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let shadows_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "shadows",
            "shadow_vertex",
            "shadow_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let quads_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "quads",
            "quad_vertex",
            "quad_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let erase_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "erase_quads",
            "quad_vertex",
            "quad_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let underlines_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "underlines",
            "underline_vertex",
            "underline_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let monochrome_sprites_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "monochrome_sprites",
            "monochrome_sprite_vertex",
            "monochrome_sprite_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let polychrome_sprites_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "polychrome_sprites",
            "polychrome_sprite_vertex",
            "polychrome_sprite_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );
        let surfaces_pipeline_state = build_pipeline_state(
            &device,
            &library,
            "surfaces",
            "surface_vertex",
            "surface_fragment",
            MTLPixelFormat::BGRA8Unorm,
        );

        let command_queue = device.new_command_queue();
        let path_atlas = PathAtlas {
            texture: None,
            msaa_texture: None,
            // Every Apple GPU has memoryless render targets, Apple silicon Macs start at Apple7.
            memoryless_msaa: device.supports_family(MTLGPUFamily::Apple7),
            last_large_use: Instant::now(),
        };
        let sprite_atlas = Arc::new(MetalAtlas::new(device.clone()));
        let core_video_texture_cache =
            CVMetalTextureCache::new(None, device.clone(), None).unwrap();

        Self {
            device,
            layer,
            presents_with_transaction: false,
            command_queue,
            paths_rasterization_pipeline_state,
            path_sprites_pipeline_state,
            shadows_pipeline_state,
            quads_pipeline_state,
            erase_pipeline_state,
            underlines_pipeline_state,
            monochrome_sprites_pipeline_state,
            polychrome_sprites_pipeline_state,
            surfaces_pipeline_state,
            unit_vertices,
            instance_buffer_pool,
            sprite_atlas,
            core_video_texture_cache,
            path_atlas,
            path_sample_count: PATH_SAMPLE_COUNT,
            drawables: Vec::new(),
            frames_presented: 0,
            last_frame: None,
            last_back_to_back: None,
            last_drawable: 0,
        }
    }

    pub fn layer(&self) -> &metal::MetalLayerRef {
        &self.layer
    }

    pub fn layer_ptr(&self) -> *mut CAMetalLayer {
        self.layer.as_ptr()
    }

    pub fn sprite_atlas(&self) -> &Arc<MetalAtlas> {
        &self.sprite_atlas
    }

    pub fn set_presents_with_transaction(&mut self, presents_with_transaction: bool) {
        self.presents_with_transaction = presents_with_transaction;
        self.layer
            .set_presents_with_transaction(presents_with_transaction);
    }

    pub fn update_drawable_size(&mut self, size: Size<DevicePixels>) {
        let size = NSSize {
            width: size.width.0 as f64,
            height: size.height.0 as f64,
        };
        unsafe {
            let _: () = msg_send![
                self.layer(),
                setDrawableSize: size
            ];
        }
        // Flux patch (memory): the path textures are made for the paths drawn ([`PathAtlas`]), not
        // for the window's size.
        // Flux patch (memory report): the layer makes new drawables at the new size.
        self.drawables.clear();
    }

    pub fn update_transparency(&self, _transparent: bool) {
        // todo(mac)?
    }

    pub fn destroy(&self) {
        // nothing to do
    }

    pub fn draw(&mut self, scene: &Scene) {
        let layer = self.layer.clone();
        let viewport_size = layer.drawable_size();
        let viewport_size: Size<DevicePixels> = size(
            (viewport_size.width.ceil() as i32).into(),
            (viewport_size.height.ceil() as i32).into(),
        );
        let drawable = if let Some(drawable) = layer.next_drawable() {
            drawable
        } else {
            log::error!(
                "failed to retrieve next drawable, drawable size: {:?}",
                viewport_size
            );
            return;
        };
        self.note_drawable(drawable.texture());
        let now = Instant::now();
        if self
            .last_frame
            .is_some_and(|last| now.duration_since(last) < BACK_TO_BACK)
        {
            self.last_back_to_back = Some(now);
        }
        self.last_frame = Some(now);
        self.last_drawable = drawable.texture().as_ptr() as usize;

        loop {
            let mut instance_buffer = self.instance_buffer_pool.lock().acquire(&self.device);

            let command_buffer = self.draw_primitives(
                scene,
                &mut instance_buffer,
                drawable.texture(),
                viewport_size,
            );

            match command_buffer {
                Ok(command_buffer) => {
                    // Flux patch: the atlas frees the space of removed tiles once the frames that
                    // may sample them have completed (`MetalAtlas::frame_committed`).
                    let frame = self.sprite_atlas.frame_committed();
                    let sprite_atlas = self.sprite_atlas.clone();
                    let instance_buffer_pool = self.instance_buffer_pool.clone();
                    let instance_buffer = Cell::new(Some(instance_buffer));
                    let block = ConcreteBlock::new(move |_| {
                        if let Some(instance_buffer) = instance_buffer.take() {
                            instance_buffer_pool.lock().release(instance_buffer);
                        }
                        sprite_atlas.frame_completed(frame);
                    });
                    let block = block.copy();
                    command_buffer.add_completed_handler(&block);

                    if self.presents_with_transaction {
                        command_buffer.commit();
                        command_buffer.wait_until_scheduled();
                        drawable.present();
                    } else {
                        command_buffer.present_drawable(drawable);
                        command_buffer.commit();
                    }
                    self.frames_presented += 1;
                    return;
                }
                Err(err) => {
                    log::error!(
                        "failed to render: {}. retrying with larger instance buffer size",
                        err
                    );
                    let mut instance_buffer_pool = self.instance_buffer_pool.lock();
                    // Flux patch (memory report): back to the pool, which counts its bytes.
                    instance_buffer_pool.release(instance_buffer);
                    let buffer_size = instance_buffer_pool.buffer_size;
                    if buffer_size >= 256 * 1024 * 1024 {
                        log::error!("instance buffer size grew too large: {}", buffer_size);
                        break;
                    }
                    instance_buffer_pool.reset(buffer_size * 2);
                    log::info!(
                        "increased instance buffer size to {}",
                        instance_buffer_pool.buffer_size
                    );
                }
            }
        }
    }

    /// Flux patch (memory report): the window's frames, path textures and atlases, the instance
    /// buffers every window shares, and what Metal has allocated for the whole process.
    pub fn graphics_memory(&self) -> GraphicsMemory {
        let mut textures: Vec<GraphicsTexture> =
            self.drawables.iter().map(|seen| seen.memory).collect();
        if let Some(texture) = &self.path_atlas.texture {
            textures.push(texture_memory(GraphicsPurpose::PathAtlas, texture));
        }
        if let Some(texture) = &self.path_atlas.msaa_texture {
            let mut memory = texture_memory(GraphicsPurpose::PathAtlasMultisample, texture);
            if self.path_atlas.memoryless_msaa {
                memory.bytes = 0;
            }
            textures.push(memory);
        }
        textures.extend(self.sprite_atlas.memory());
        let instance_bytes = self.instance_buffer_pool.lock().live_bytes as u64;
        let shared = (instance_bytes > 0)
            .then_some(GraphicsTexture {
                purpose: GraphicsPurpose::InstanceBuffer,
                width: 0,
                height: 0,
                bytes: instance_bytes,
            })
            .into_iter()
            .collect();
        GraphicsMemory {
            textures,
            shared,
            frames_presented: self.frames_presented,
            device_allocated: Some(self.device.current_allocated_size()),
        }
    }

    /// Flux patch (memory, 2026-12-18): lets the drawables go that the window doesn't need now —
    /// called on every tick of the display link. The layer keeps up to `maximumDrawableCount` (3)
    /// drawables the size of the window — 33 MB each for a 1800×1130 window at 2× — however
    /// rarely the window draws: after [`SPARE_DRAWABLES_AFTER`] without frames only the one on
    /// screen is needed, and with frames only now and then (a blinking cursor) two. The layer makes
    /// more again as frames come back to back.
    pub fn release_idle_drawables(&mut self) {
        let quiet = |at: Option<Instant>| at.is_none_or(|at| at.elapsed() >= SPARE_DRAWABLES_AFTER);
        let needed = if quiet(self.last_frame) {
            1
        } else if quiet(self.last_back_to_back) {
            2
        } else {
            return;
        };
        if self.drawables.len() > needed {
            self.release_spare_drawables();
        }
    }

    /// Flux patch (memory, 2026-12-18): lets go of the drawables the layer keeps for the next
    /// frames — all but the one on screen, which the window server holds, so the window goes on
    /// showing it. A hidden window (minimized, on another desktop, covered) calls this as it hides.
    /// A change of `drawableSize` is what makes a layer drop its free drawables, at once — a smaller
    /// `maximumDrawableCount` doesn't (`perf/memory-2026-12-17/drawables-2026-12-18`) —, so the
    /// size goes away and straight back; the next frame makes a drawable of the same size.
    pub fn release_spare_drawables(&mut self) {
        if self.drawables.len() <= 1 {
            return;
        }
        let size = self.layer.drawable_size();
        let size = NSSize {
            width: size.width,
            height: size.height,
        };
        unsafe {
            let _: () = msg_send![
                self.layer(),
                setDrawableSize: NSSize { width: 1., height: 1. }
            ];
            let _: () = msg_send![self.layer(), setDrawableSize: size];
        }
        let shown = self.last_drawable;
        let before = self.drawables.len();
        self.drawables.retain(|seen| seen.texture == shown);
        log::debug!(
            "released {} spare drawables",
            before - self.drawables.len()
        );
    }

    /// Flux patch (memory report): counts a drawable the layer gave, once.
    fn note_drawable(&mut self, texture: &metal::TextureRef) {
        let id = texture.as_ptr() as usize;
        if self.drawables.iter().any(|seen| seen.texture == id) {
            return;
        }
        // The layer keeps at most `maximumDrawableCount`: one more replaced one of them.
        if self.drawables.len() >= self.layer.maximum_drawable_count() as usize {
            self.drawables.remove(0);
        }
        let memory = texture_memory(GraphicsPurpose::Frame, texture);
        log::debug!(
            "drawable {}: {}×{}, {:.1} MB",
            self.drawables.len() + 1,
            memory.width,
            memory.height,
            memory.bytes as f64 / (1024. * 1024.)
        );
        self.drawables.push(SeenDrawable {
            texture: id,
            memory,
        });
    }

    /// Flux patch (headless scenario screenshots): renders `scene` into an offscreen texture the
    /// size of the drawable and returns its pixels — RGBA with premultiplied alpha (the glass
    /// behind a transparent window is not there). Needs neither the window server nor a visible
    /// window: it works on a locked screen and for an occluded window.
    pub fn render_to_image(&mut self, scene: &Scene) -> Option<image::RgbaImage> {
        let drawable_size = self.layer.drawable_size();
        let (width, height) = (
            drawable_size.width.ceil() as u64,
            drawable_size.height.ceil() as u64,
        );
        if width == 0 || height == 0 {
            return None;
        }
        let viewport_size: Size<DevicePixels> =
            size((width as i32).into(), (height as i32).into());
        let descriptor = metal::TextureDescriptor::new();
        descriptor.set_texture_type(metal::MTLTextureType::D2);
        descriptor.set_pixel_format(MTLPixelFormat::BGRA8Unorm);
        descriptor.set_width(width);
        descriptor.set_height(height);
        descriptor.set_usage(
            metal::MTLTextureUsage::RenderTarget | metal::MTLTextureUsage::ShaderRead,
        );
        descriptor.set_storage_mode(metal::MTLStorageMode::Managed);
        let texture = self.device.new_texture(&descriptor);
        loop {
            let mut instance_buffer = self.instance_buffer_pool.lock().acquire(&self.device);
            match self.draw_primitives(scene, &mut instance_buffer, &texture, viewport_size) {
                Ok(command_buffer) => {
                    let blit = command_buffer.new_blit_command_encoder();
                    blit.synchronize_resource(&texture);
                    blit.end_encoding();
                    command_buffer.commit();
                    command_buffer.wait_until_completed();
                    self.instance_buffer_pool.lock().release(instance_buffer);
                    break;
                }
                Err(err) => {
                    log::error!("failed to render offscreen: {err}");
                    let mut instance_buffer_pool = self.instance_buffer_pool.lock();
                    instance_buffer_pool.release(instance_buffer);
                    let buffer_size = instance_buffer_pool.buffer_size;
                    if buffer_size >= 256 * 1024 * 1024 {
                        return None;
                    }
                    instance_buffer_pool.reset(buffer_size * 2);
                }
            }
        }
        let mut bytes = vec![0u8; (width * height * 4) as usize];
        texture.get_bytes(
            bytes.as_mut_ptr() as *mut c_void,
            width * 4,
            metal::MTLRegion::new_2d(0, 0, width, height),
            0,
        );
        // BGRA → RGBA.
        for pixel in bytes.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        image::RgbaImage::from_raw(width as u32, height as u32, bytes)
    }

    /// Flux patch: draws into `target` — the layer's drawable, or an offscreen texture
    /// ([`Self::render_to_image`]).
    fn draw_primitives(
        &mut self,
        scene: &Scene,
        instance_buffer: &mut InstanceBuffer,
        target: &metal::TextureRef,
        viewport_size: Size<DevicePixels>,
    ) -> Result<metal::CommandBuffer> {
        let command_queue = self.command_queue.clone();
        let command_buffer = command_queue.new_command_buffer();
        let alpha = if self.layer.is_opaque() { 1. } else { 0. };
        let mut instance_offset = 0;

        let mut command_encoder = new_command_encoder(
            command_buffer,
            target,
            viewport_size,
            |color_attachment| {
                color_attachment.set_load_action(metal::MTLLoadAction::Clear);
                color_attachment.set_clear_color(metal::MTLClearColor::new(0., 0., 0., alpha));
            },
        );

        for batch in scene.batches() {
            let ok = match batch {
                PrimitiveBatch::Shadows(shadows) => self.draw_shadows(
                    shadows,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
                PrimitiveBatch::Quads(quads) => self.draw_quads(
                    quads,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
                PrimitiveBatch::Paths(paths) => {
                    command_encoder.end_encoding();

                    let pass = self.draw_paths_to_intermediate(
                        paths,
                        instance_buffer,
                        &mut instance_offset,
                        viewport_size,
                        command_buffer,
                    );

                    command_encoder = new_command_encoder(
                        command_buffer,
                        target,
                        viewport_size,
                        |color_attachment| {
                            color_attachment.set_load_action(metal::MTLLoadAction::Load);
                        },
                    );

                    match pass {
                        PathsPass::Empty => true,
                        PathsPass::Drawn(region) => self.draw_paths_from_intermediate(
                            paths,
                            region,
                            instance_buffer,
                            &mut instance_offset,
                            viewport_size,
                            command_encoder,
                        ),
                        PathsPass::Failed => false,
                    }
                }
                PrimitiveBatch::Underlines(underlines) => self.draw_underlines(
                    underlines,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
                PrimitiveBatch::MonochromeSprites {
                    texture_id,
                    sprites,
                } => self.draw_monochrome_sprites(
                    texture_id,
                    sprites,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
                PrimitiveBatch::PolychromeSprites {
                    texture_id,
                    sprites,
                } => self.draw_polychrome_sprites(
                    texture_id,
                    sprites,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
                PrimitiveBatch::Surfaces(surfaces) => self.draw_surfaces(
                    surfaces,
                    instance_buffer,
                    &mut instance_offset,
                    viewport_size,
                    command_encoder,
                ),
            };
            if !ok {
                command_encoder.end_encoding();
                anyhow::bail!(
                    "scene too large: {} paths, {} shadows, {} quads, {} underlines, {} mono, {} poly, {} surfaces",
                    scene.paths.len(),
                    scene.shadows.len(),
                    scene.quads.len(),
                    scene.underlines.len(),
                    scene.monochrome_sprites.len(),
                    scene.polychrome_sprites.len(),
                    scene.surfaces.len(),
                );
            }
        }

        command_encoder.end_encoding();

        instance_buffer.metal_buffer.did_modify_range(NSRange {
            location: 0,
            length: instance_offset as NSUInteger,
        });
        Ok(command_buffer.to_owned())
    }

    fn draw_paths_to_intermediate(
        &mut self,
        paths: &[Path<ScaledPixels>],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_buffer: &metal::CommandBufferRef,
    ) -> PathsPass {
        let Some(region) = paths_region(paths, viewport_size) else {
            return PathsPass::Empty;
        };
        self.path_atlas.prepare(
            &self.device,
            region.size,
            viewport_size,
            self.path_sample_count,
        );
        let Some(intermediate_texture) = &self.path_atlas.texture else {
            return PathsPass::Empty;
        };
        let atlas_size = texture_size(intermediate_texture);
        let atlas_origin = region_origin(region);

        let render_pass_descriptor = metal::RenderPassDescriptor::new();
        let color_attachment = render_pass_descriptor
            .color_attachments()
            .object_at(0)
            .unwrap();
        color_attachment.set_load_action(metal::MTLLoadAction::Clear);
        color_attachment.set_clear_color(metal::MTLClearColor::new(0., 0., 0., 0.));

        if let Some(msaa_texture) = &self.path_atlas.msaa_texture {
            color_attachment.set_texture(Some(msaa_texture));
            color_attachment.set_resolve_texture(Some(intermediate_texture));
            color_attachment.set_store_action(metal::MTLStoreAction::MultisampleResolve);
        } else {
            color_attachment.set_texture(Some(intermediate_texture));
            color_attachment.set_store_action(metal::MTLStoreAction::Store);
        }

        let command_encoder = command_buffer.new_render_command_encoder(render_pass_descriptor);
        command_encoder.set_render_pipeline_state(&self.paths_rasterization_pipeline_state);

        align_offset(instance_offset);
        let mut vertices = Vec::new();
        for path in paths {
            vertices.extend(path.vertices.iter().map(|v| PathRasterizationVertex {
                xy_position: v.xy_position,
                st_position: v.st_position,
                color: path.color,
                bounds: path.bounds.intersect(&path.content_mask.bounds),
            }));
        }
        let vertices_bytes_len = mem::size_of_val(vertices.as_slice());
        let next_offset = *instance_offset + vertices_bytes_len;
        if next_offset > instance_buffer.size {
            command_encoder.end_encoding();
            return PathsPass::Failed;
        }
        command_encoder.set_vertex_buffer(
            PathRasterizationInputIndex::Vertices as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_vertex_bytes(
            PathRasterizationInputIndex::AtlasSize as u64,
            mem::size_of_val(&atlas_size) as u64,
            &atlas_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_vertex_bytes(
            PathRasterizationInputIndex::AtlasOrigin as u64,
            mem::size_of_val(&atlas_origin) as u64,
            &atlas_origin as *const PointF as *const _,
        );
        command_encoder.set_fragment_bytes(
            PathRasterizationInputIndex::AtlasOrigin as u64,
            mem::size_of_val(&atlas_origin) as u64,
            &atlas_origin as *const PointF as *const _,
        );
        command_encoder.set_fragment_buffer(
            PathRasterizationInputIndex::Vertices as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };
        unsafe {
            ptr::copy_nonoverlapping(
                vertices.as_ptr() as *const u8,
                buffer_contents,
                vertices_bytes_len,
            );
        }
        command_encoder.draw_primitives(
            metal::MTLPrimitiveType::Triangle,
            0,
            vertices.len() as u64,
        );
        *instance_offset = next_offset;

        command_encoder.end_encoding();
        PathsPass::Drawn(region)
    }

    fn draw_shadows(
        &self,
        shadows: &[Shadow],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        if shadows.is_empty() {
            return true;
        }
        align_offset(instance_offset);

        command_encoder.set_render_pipeline_state(&self.shadows_pipeline_state);
        command_encoder.set_vertex_buffer(
            ShadowInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_buffer(
            ShadowInputIndex::Shadows as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_fragment_buffer(
            ShadowInputIndex::Shadows as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );

        command_encoder.set_vertex_bytes(
            ShadowInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );

        let shadow_bytes_len = mem::size_of_val(shadows);
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };

        let next_offset = *instance_offset + shadow_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        unsafe {
            ptr::copy_nonoverlapping(
                shadows.as_ptr() as *const u8,
                buffer_contents,
                shadow_bytes_len,
            );
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            shadows.len() as u64,
        );
        *instance_offset = next_offset;
        true
    }

    fn draw_quads(
        &self,
        quads: &[Quad],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        // Flux patch: preserve the scene order across native surface cutouts.
        quads
            .chunk_by(|a, b| a.background.erase == b.background.erase)
            .all(|run| {
                self.draw_quad_run(
                    run,
                    instance_buffer,
                    instance_offset,
                    viewport_size,
                    command_encoder,
                )
            })
    }

    fn draw_quad_run(
        &self,
        quads: &[Quad],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        if quads.is_empty() {
            return true;
        }
        align_offset(instance_offset);

        command_encoder.set_render_pipeline_state(if quads[0].background.erase != 0 {
            &self.erase_pipeline_state
        } else {
            &self.quads_pipeline_state
        });
        command_encoder.set_vertex_buffer(
            QuadInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_buffer(
            QuadInputIndex::Quads as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_fragment_buffer(
            QuadInputIndex::Quads as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );

        command_encoder.set_vertex_bytes(
            QuadInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );

        let quad_bytes_len = mem::size_of_val(quads);
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };

        let next_offset = *instance_offset + quad_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        unsafe {
            ptr::copy_nonoverlapping(quads.as_ptr() as *const u8, buffer_contents, quad_bytes_len);
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            quads.len() as u64,
        );
        *instance_offset = next_offset;
        true
    }

    fn draw_paths_from_intermediate(
        &self,
        paths: &[Path<ScaledPixels>],
        region: Bounds<DevicePixels>,
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        let Some(first_path) = paths.first() else {
            return true;
        };

        let Some(ref intermediate_texture) = self.path_atlas.texture else {
            return false;
        };
        let atlas_size = texture_size(intermediate_texture);
        let atlas_origin = region_origin(region);

        command_encoder.set_render_pipeline_state(&self.path_sprites_pipeline_state);
        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );

        command_encoder.set_vertex_bytes(
            SpriteInputIndex::AtlasTextureSize as u64,
            mem::size_of_val(&atlas_size) as u64,
            &atlas_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::AtlasOrigin as u64,
            mem::size_of_val(&atlas_origin) as u64,
            &atlas_origin as *const PointF as *const _,
        );

        command_encoder.set_fragment_texture(
            SpriteInputIndex::AtlasTexture as u64,
            Some(intermediate_texture),
        );

        // When copying paths from the intermediate texture to the drawable,
        // each pixel must only be copied once, in case of transparent paths.
        //
        // If all paths have the same draw order, then their bounds are all
        // disjoint, so we can copy each path's bounds individually. If this
        // batch combines different draw orders, we perform a single copy
        // for a minimal spanning rect.
        let sprites;
        if paths.last().unwrap().order == first_path.order {
            sprites = paths
                .iter()
                .map(|path| PathSprite {
                    bounds: path.clipped_bounds(),
                })
                .collect();
        } else {
            let mut bounds = first_path.clipped_bounds();
            for path in paths.iter().skip(1) {
                bounds = bounds.union(&path.clipped_bounds());
            }
            sprites = vec![PathSprite { bounds }];
        }

        align_offset(instance_offset);
        let sprite_bytes_len = mem::size_of_val(sprites.as_slice());
        let next_offset = *instance_offset + sprite_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Sprites as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );

        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };
        unsafe {
            ptr::copy_nonoverlapping(
                sprites.as_ptr() as *const u8,
                buffer_contents,
                sprite_bytes_len,
            );
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            sprites.len() as u64,
        );
        *instance_offset = next_offset;

        true
    }

    fn draw_underlines(
        &self,
        underlines: &[Underline],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        if underlines.is_empty() {
            return true;
        }
        align_offset(instance_offset);

        command_encoder.set_render_pipeline_state(&self.underlines_pipeline_state);
        command_encoder.set_vertex_buffer(
            UnderlineInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_buffer(
            UnderlineInputIndex::Underlines as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_fragment_buffer(
            UnderlineInputIndex::Underlines as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );

        command_encoder.set_vertex_bytes(
            UnderlineInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );

        let underline_bytes_len = mem::size_of_val(underlines);
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };

        let next_offset = *instance_offset + underline_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        unsafe {
            ptr::copy_nonoverlapping(
                underlines.as_ptr() as *const u8,
                buffer_contents,
                underline_bytes_len,
            );
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            underlines.len() as u64,
        );
        *instance_offset = next_offset;
        true
    }

    fn draw_monochrome_sprites(
        &self,
        texture_id: AtlasTextureId,
        sprites: &[MonochromeSprite],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        if sprites.is_empty() {
            return true;
        }
        align_offset(instance_offset);

        let sprite_bytes_len = mem::size_of_val(sprites);
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };

        let next_offset = *instance_offset + sprite_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        let texture = self.sprite_atlas.metal_texture(texture_id);
        let texture_size = size(
            DevicePixels(texture.width() as i32),
            DevicePixels(texture.height() as i32),
        );
        command_encoder.set_render_pipeline_state(&self.monochrome_sprites_pipeline_state);
        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Sprites as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::AtlasTextureSize as u64,
            mem::size_of_val(&texture_size) as u64,
            &texture_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_fragment_buffer(
            SpriteInputIndex::Sprites as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_fragment_texture(SpriteInputIndex::AtlasTexture as u64, Some(&texture));

        unsafe {
            ptr::copy_nonoverlapping(
                sprites.as_ptr() as *const u8,
                buffer_contents,
                sprite_bytes_len,
            );
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            sprites.len() as u64,
        );
        *instance_offset = next_offset;
        true
    }

    fn draw_polychrome_sprites(
        &self,
        texture_id: AtlasTextureId,
        sprites: &[PolychromeSprite],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        if sprites.is_empty() {
            return true;
        }
        align_offset(instance_offset);

        let texture = self.sprite_atlas.metal_texture(texture_id);
        let texture_size = size(
            DevicePixels(texture.width() as i32),
            DevicePixels(texture.height() as i32),
        );
        command_encoder.set_render_pipeline_state(&self.polychrome_sprites_pipeline_state);
        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_buffer(
            SpriteInputIndex::Sprites as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_vertex_bytes(
            SpriteInputIndex::AtlasTextureSize as u64,
            mem::size_of_val(&texture_size) as u64,
            &texture_size as *const Size<DevicePixels> as *const _,
        );
        command_encoder.set_fragment_buffer(
            SpriteInputIndex::Sprites as u64,
            Some(&instance_buffer.metal_buffer),
            *instance_offset as u64,
        );
        command_encoder.set_fragment_texture(SpriteInputIndex::AtlasTexture as u64, Some(&texture));

        let sprite_bytes_len = mem::size_of_val(sprites);
        let buffer_contents =
            unsafe { (instance_buffer.metal_buffer.contents() as *mut u8).add(*instance_offset) };

        let next_offset = *instance_offset + sprite_bytes_len;
        if next_offset > instance_buffer.size {
            return false;
        }

        unsafe {
            ptr::copy_nonoverlapping(
                sprites.as_ptr() as *const u8,
                buffer_contents,
                sprite_bytes_len,
            );
        }

        command_encoder.draw_primitives_instanced(
            metal::MTLPrimitiveType::Triangle,
            0,
            6,
            sprites.len() as u64,
        );
        *instance_offset = next_offset;
        true
    }

    fn draw_surfaces(
        &mut self,
        surfaces: &[PaintSurface],
        instance_buffer: &mut InstanceBuffer,
        instance_offset: &mut usize,
        viewport_size: Size<DevicePixels>,
        command_encoder: &metal::RenderCommandEncoderRef,
    ) -> bool {
        command_encoder.set_render_pipeline_state(&self.surfaces_pipeline_state);
        command_encoder.set_vertex_buffer(
            SurfaceInputIndex::Vertices as u64,
            Some(&self.unit_vertices),
            0,
        );
        command_encoder.set_vertex_bytes(
            SurfaceInputIndex::ViewportSize as u64,
            mem::size_of_val(&viewport_size) as u64,
            &viewport_size as *const Size<DevicePixels> as *const _,
        );

        for surface in surfaces {
            let texture_size = size(
                DevicePixels::from(surface.image_buffer.get_width() as i32),
                DevicePixels::from(surface.image_buffer.get_height() as i32),
            );

            assert_eq!(
                surface.image_buffer.get_pixel_format(),
                kCVPixelFormatType_420YpCbCr8BiPlanarFullRange
            );

            let y_texture = self
                .core_video_texture_cache
                .create_texture_from_image(
                    surface.image_buffer.as_concrete_TypeRef(),
                    None,
                    MTLPixelFormat::R8Unorm,
                    surface.image_buffer.get_width_of_plane(0),
                    surface.image_buffer.get_height_of_plane(0),
                    0,
                )
                .unwrap();
            let cb_cr_texture = self
                .core_video_texture_cache
                .create_texture_from_image(
                    surface.image_buffer.as_concrete_TypeRef(),
                    None,
                    MTLPixelFormat::RG8Unorm,
                    surface.image_buffer.get_width_of_plane(1),
                    surface.image_buffer.get_height_of_plane(1),
                    1,
                )
                .unwrap();

            align_offset(instance_offset);
            let next_offset = *instance_offset + mem::size_of::<SurfaceBounds>();
            if next_offset > instance_buffer.size {
                return false;
            }

            command_encoder.set_vertex_buffer(
                SurfaceInputIndex::Surfaces as u64,
                Some(&instance_buffer.metal_buffer),
                *instance_offset as u64,
            );
            // Flux patch (FluxGram part 4): the fragment shader rounds the corners.
            command_encoder.set_fragment_buffer(
                SurfaceInputIndex::Surfaces as u64,
                Some(&instance_buffer.metal_buffer),
                *instance_offset as u64,
            );
            command_encoder.set_vertex_bytes(
                SurfaceInputIndex::TextureSize as u64,
                mem::size_of_val(&texture_size) as u64,
                &texture_size as *const Size<DevicePixels> as *const _,
            );
            // let y_texture = y_texture.get_texture().unwrap().
            command_encoder.set_fragment_texture(SurfaceInputIndex::YTexture as u64, unsafe {
                let texture = CVMetalTextureGetTexture(y_texture.as_concrete_TypeRef());
                Some(metal::TextureRef::from_ptr(texture as *mut _))
            });
            command_encoder.set_fragment_texture(SurfaceInputIndex::CbCrTexture as u64, unsafe {
                let texture = CVMetalTextureGetTexture(cb_cr_texture.as_concrete_TypeRef());
                Some(metal::TextureRef::from_ptr(texture as *mut _))
            });

            unsafe {
                let buffer_contents = (instance_buffer.metal_buffer.contents() as *mut u8)
                    .add(*instance_offset)
                    as *mut SurfaceBounds;
                ptr::write(
                    buffer_contents,
                    SurfaceBounds {
                        bounds: surface.bounds,
                        content_mask: surface.content_mask.clone(),
                        corner_radii: surface.corner_radii.clone(),
                        opacity: surface.opacity,
                    },
                );
            }

            command_encoder.draw_primitives(metal::MTLPrimitiveType::Triangle, 0, 6);
            *instance_offset = next_offset;
        }
        true
    }
}

/// Flux patch (memory report): a texture's size and what Metal allocated for it.
fn texture_memory(purpose: GraphicsPurpose, texture: &metal::TextureRef) -> GraphicsTexture {
    GraphicsTexture {
        purpose,
        width: texture.width() as u32,
        height: texture.height() as u32,
        bytes: texture.allocated_size(),
    }
}

impl PathAtlas {
    /// Makes the textures fit a batch covering `needed` device pixels of a frame of
    /// `viewport_size` ([`path_atlas_resize`]).
    fn prepare(
        &mut self,
        device: &metal::DeviceRef,
        needed: Size<DevicePixels>,
        viewport_size: Size<DevicePixels>,
        sample_count: u32,
    ) {
        let now = Instant::now();
        let current = self.texture.as_ref().map(|texture| texture_size(texture));
        if let Some(current) = current
            && uses_more_than_half(needed, current)
        {
            self.last_large_use = now;
        }
        let stale = now.duration_since(self.last_large_use) >= PATH_ATLAS_SHRINK_AFTER;
        let Some(size) = path_atlas_resize(current, needed, viewport_size, stale) else {
            return;
        };

        let descriptor = metal::TextureDescriptor::new();
        descriptor.set_width(size.width.0 as u64);
        descriptor.set_height(size.height.0 as u64);
        descriptor.set_pixel_format(metal::MTLPixelFormat::BGRA8Unorm);
        descriptor
            .set_usage(metal::MTLTextureUsage::RenderTarget | metal::MTLTextureUsage::ShaderRead);
        // Only the GPU touches it (macOS's default is managed: a copy in system memory on Intel).
        descriptor.set_storage_mode(metal::MTLStorageMode::Private);
        self.texture = Some(device.new_texture(&descriptor));
        self.msaa_texture = (sample_count > 1).then(|| {
            descriptor.set_texture_type(metal::MTLTextureType::D2Multisample);
            descriptor.set_sample_count(sample_count as _);
            if self.memoryless_msaa {
                descriptor.set_storage_mode(metal::MTLStorageMode::Memoryless);
                descriptor.set_usage(metal::MTLTextureUsage::RenderTarget);
            }
            device.new_texture(&descriptor)
        });
        self.last_large_use = now;
        log::debug!(
            "path atlas: {}×{} for a batch of {}×{} (frame {}×{}), memoryless MSAA: {}",
            size.width.0,
            size.height.0,
            needed.width.0,
            needed.height.0,
            viewport_size.width.0,
            viewport_size.height.0,
            self.memoryless_msaa
        );
    }
}

/// Flux patch (memory): the size to remake the [`PathAtlas`] at for a batch covering `needed`
/// device pixels, or `None` to keep the `current` textures. They grow to fit the batch — and what
/// they fit already, so that alternately wide and tall batches don't remake them every frame — and
/// shrink to it once they have been more than twice too large for a while (`stale`). Sides are
/// rounded up to [`PATH_ATLAS_STEP`], at most the frame's.
fn path_atlas_resize(
    current: Option<Size<DevicePixels>>,
    needed: Size<DevicePixels>,
    viewport_size: Size<DevicePixels>,
    stale: bool,
) -> Option<Size<DevicePixels>> {
    let side = |needed: DevicePixels, frame: DevicePixels| {
        let rounded = (needed.0.max(1) as u32).div_ceil(PATH_ATLAS_STEP) * PATH_ATLAS_STEP;
        DevicePixels((rounded as i32).min(frame.0.max(needed.0)).max(1))
    };
    let fitted = |needed: Size<DevicePixels>| {
        size(
            side(needed.width, viewport_size.width),
            side(needed.height, viewport_size.height),
        )
    };
    let Some(current) = current else {
        return Some(fitted(needed));
    };
    if needed.width > current.width || needed.height > current.height {
        return Some(fitted(size(
            needed.width.max(current.width),
            needed.height.max(current.height),
        )));
    }
    let shrunk = fitted(needed);
    (stale && !uses_more_than_half(shrunk, current)).then_some(shrunk)
}

/// Whether `needed` takes more than half of the area of `size`.
fn uses_more_than_half(needed: Size<DevicePixels>, size: Size<DevicePixels>) -> bool {
    let area = |size: Size<DevicePixels>| i64::from(size.width.0) * i64::from(size.height.0);
    area(needed) * 2 > area(size)
}

/// Flux patch (memory): the device pixels a batch of paths covers in a frame of `viewport_size` —
/// the union of their clipped bounds, rounded out to whole pixels and kept inside the frame (the
/// sprites that copy them into the frame never reach further); `None` when that's nothing.
fn paths_region(
    paths: &[Path<ScaledPixels>],
    viewport_size: Size<DevicePixels>,
) -> Option<Bounds<DevicePixels>> {
    let bounds = paths
        .iter()
        .map(|path| path.clipped_bounds())
        .filter(|bounds| !bounds.is_empty())
        .reduce(|region, bounds| region.union(&bounds))?;
    let left = (bounds.origin.x.0.floor() as i32).max(0);
    let top = (bounds.origin.y.0.floor() as i32).max(0);
    let right =
        ((bounds.origin.x.0 + bounds.size.width.0).ceil() as i32).min(viewport_size.width.0);
    let bottom =
        ((bounds.origin.y.0 + bounds.size.height.0).ceil() as i32).min(viewport_size.height.0);
    (right > left && bottom > top).then(|| Bounds {
        origin: point(DevicePixels(left), DevicePixels(top)),
        size: size(DevicePixels(right - left), DevicePixels(bottom - top)),
    })
}

fn texture_size(texture: &metal::TextureRef) -> Size<DevicePixels> {
    size(
        DevicePixels(texture.width() as i32),
        DevicePixels(texture.height() as i32),
    )
}

/// Where the [`PathAtlas`] starts in the frame, for the shaders.
fn region_origin(region: Bounds<DevicePixels>) -> PointF {
    point(region.origin.x.0 as f32, region.origin.y.0 as f32)
}

fn new_command_encoder<'a>(
    command_buffer: &'a metal::CommandBufferRef,
    target: &'a metal::TextureRef,
    viewport_size: Size<DevicePixels>,
    configure_color_attachment: impl Fn(&RenderPassColorAttachmentDescriptorRef),
) -> &'a metal::RenderCommandEncoderRef {
    let render_pass_descriptor = metal::RenderPassDescriptor::new();
    let color_attachment = render_pass_descriptor
        .color_attachments()
        .object_at(0)
        .unwrap();
    color_attachment.set_texture(Some(target));
    color_attachment.set_store_action(metal::MTLStoreAction::Store);
    configure_color_attachment(color_attachment);

    let command_encoder = command_buffer.new_render_command_encoder(render_pass_descriptor);
    command_encoder.set_viewport(metal::MTLViewport {
        originX: 0.0,
        originY: 0.0,
        width: i32::from(viewport_size.width) as f64,
        height: i32::from(viewport_size.height) as f64,
        znear: 0.0,
        zfar: 1.0,
    });
    command_encoder
}

fn build_pipeline_state(
    device: &metal::DeviceRef,
    library: &metal::LibraryRef,
    label: &str,
    vertex_fn_name: &str,
    fragment_fn_name: &str,
    pixel_format: metal::MTLPixelFormat,
) -> metal::RenderPipelineState {
    let vertex_fn = library
        .get_function(vertex_fn_name, None)
        .expect("error locating vertex function");
    let fragment_fn = library
        .get_function(fragment_fn_name, None)
        .expect("error locating fragment function");

    let descriptor = metal::RenderPipelineDescriptor::new();
    descriptor.set_label(label);
    descriptor.set_vertex_function(Some(vertex_fn.as_ref()));
    descriptor.set_fragment_function(Some(fragment_fn.as_ref()));
    let color_attachment = descriptor.color_attachments().object_at(0).unwrap();
    color_attachment.set_pixel_format(pixel_format);
    color_attachment.set_blending_enabled(true);
    color_attachment.set_rgb_blend_operation(metal::MTLBlendOperation::Add);
    color_attachment.set_alpha_blend_operation(metal::MTLBlendOperation::Add);
    if label == "erase_quads" {
        color_attachment.set_source_rgb_blend_factor(metal::MTLBlendFactor::Zero);
        color_attachment.set_source_alpha_blend_factor(metal::MTLBlendFactor::Zero);
        color_attachment
            .set_destination_rgb_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);
        color_attachment
            .set_destination_alpha_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);
    } else {
        color_attachment.set_source_rgb_blend_factor(metal::MTLBlendFactor::SourceAlpha);
        color_attachment.set_source_alpha_blend_factor(metal::MTLBlendFactor::One);
        color_attachment
            .set_destination_rgb_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);
        color_attachment.set_destination_alpha_blend_factor(metal::MTLBlendFactor::One);
    }

    device
        .new_render_pipeline_state(&descriptor)
        .expect("could not create render pipeline state")
}

fn build_path_sprite_pipeline_state(
    device: &metal::DeviceRef,
    library: &metal::LibraryRef,
    label: &str,
    vertex_fn_name: &str,
    fragment_fn_name: &str,
    pixel_format: metal::MTLPixelFormat,
) -> metal::RenderPipelineState {
    let vertex_fn = library
        .get_function(vertex_fn_name, None)
        .expect("error locating vertex function");
    let fragment_fn = library
        .get_function(fragment_fn_name, None)
        .expect("error locating fragment function");

    let descriptor = metal::RenderPipelineDescriptor::new();
    descriptor.set_label(label);
    descriptor.set_vertex_function(Some(vertex_fn.as_ref()));
    descriptor.set_fragment_function(Some(fragment_fn.as_ref()));
    let color_attachment = descriptor.color_attachments().object_at(0).unwrap();
    color_attachment.set_pixel_format(pixel_format);
    color_attachment.set_blending_enabled(true);
    color_attachment.set_rgb_blend_operation(metal::MTLBlendOperation::Add);
    color_attachment.set_alpha_blend_operation(metal::MTLBlendOperation::Add);
    color_attachment.set_source_rgb_blend_factor(metal::MTLBlendFactor::One);
    color_attachment.set_source_alpha_blend_factor(metal::MTLBlendFactor::One);
    color_attachment.set_destination_rgb_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);
    color_attachment.set_destination_alpha_blend_factor(metal::MTLBlendFactor::One);

    device
        .new_render_pipeline_state(&descriptor)
        .expect("could not create render pipeline state")
}

fn build_path_rasterization_pipeline_state(
    device: &metal::DeviceRef,
    library: &metal::LibraryRef,
    label: &str,
    vertex_fn_name: &str,
    fragment_fn_name: &str,
    pixel_format: metal::MTLPixelFormat,
    path_sample_count: u32,
) -> metal::RenderPipelineState {
    let vertex_fn = library
        .get_function(vertex_fn_name, None)
        .expect("error locating vertex function");
    let fragment_fn = library
        .get_function(fragment_fn_name, None)
        .expect("error locating fragment function");

    let descriptor = metal::RenderPipelineDescriptor::new();
    descriptor.set_label(label);
    descriptor.set_vertex_function(Some(vertex_fn.as_ref()));
    descriptor.set_fragment_function(Some(fragment_fn.as_ref()));
    if path_sample_count > 1 {
        descriptor.set_raster_sample_count(path_sample_count as _);
        descriptor.set_alpha_to_coverage_enabled(false);
    }
    let color_attachment = descriptor.color_attachments().object_at(0).unwrap();
    color_attachment.set_pixel_format(pixel_format);
    color_attachment.set_blending_enabled(true);
    color_attachment.set_rgb_blend_operation(metal::MTLBlendOperation::Add);
    color_attachment.set_alpha_blend_operation(metal::MTLBlendOperation::Add);
    color_attachment.set_source_rgb_blend_factor(metal::MTLBlendFactor::One);
    color_attachment.set_source_alpha_blend_factor(metal::MTLBlendFactor::One);
    color_attachment.set_destination_rgb_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);
    color_attachment.set_destination_alpha_blend_factor(metal::MTLBlendFactor::OneMinusSourceAlpha);

    device
        .new_render_pipeline_state(&descriptor)
        .expect("could not create render pipeline state")
}

// Align to multiples of 256 make Metal happy.
fn align_offset(offset: &mut usize) {
    *offset = (*offset).div_ceil(256) * 256;
}

#[repr(C)]
enum ShadowInputIndex {
    Vertices = 0,
    Shadows = 1,
    ViewportSize = 2,
}

#[repr(C)]
enum QuadInputIndex {
    Vertices = 0,
    Quads = 1,
    ViewportSize = 2,
}

#[repr(C)]
enum UnderlineInputIndex {
    Vertices = 0,
    Underlines = 1,
    ViewportSize = 2,
}

#[repr(C)]
enum SpriteInputIndex {
    Vertices = 0,
    Sprites = 1,
    ViewportSize = 2,
    AtlasTextureSize = 3,
    AtlasTexture = 4,
    /// Flux patch (memory): where the [`PathAtlas`] starts in the frame, for the path sprites.
    AtlasOrigin = 5,
}

#[repr(C)]
enum SurfaceInputIndex {
    Vertices = 0,
    Surfaces = 1,
    ViewportSize = 2,
    TextureSize = 3,
    YTexture = 4,
    CbCrTexture = 5,
}

#[repr(C)]
enum PathRasterizationInputIndex {
    Vertices = 0,
    /// Flux patch (memory): the [`PathAtlas`]'s size (gpui 0.2.2: the viewport's, `ViewportSize`)
    /// and where it starts in the frame.
    AtlasSize = 1,
    AtlasOrigin = 2,
}

#[derive(Clone, Debug, Eq, PartialEq)]
#[repr(C)]
pub struct PathSprite {
    pub bounds: Bounds<ScaledPixels>,
}

#[derive(Clone, Debug, PartialEq)]
#[repr(C)]
pub struct SurfaceBounds {
    pub bounds: Bounds<ScaledPixels>,
    pub content_mask: ContentMask<ScaledPixels>,
    /// Flux patch (FluxGram part 4): rounded corners and opacity.
    pub corner_radii: Corners<ScaledPixels>,
    pub opacity: f32,
}

/// Flux patch (memory): run from `vendor/gpui` with `cargo test --lib --features
/// test-support,runtime_shaders path_atlas` — gpui isn't a member of Flux's workspace.
#[cfg(test)]
mod path_atlas_tests {
    use super::*;
    use crate::{Pixels, px};

    fn device(width: i32, height: i32) -> Size<DevicePixels> {
        size(DevicePixels(width), DevicePixels(height))
    }

    /// A triangle across `bounds`, clipped to `mask`, at a scale factor of 2.
    fn path(bounds: Bounds<Pixels>, mask: Bounds<Pixels>) -> Path<ScaledPixels> {
        let mut path = Path::new(bounds.origin);
        path.push_triangle(
            (bounds.origin, bounds.top_right(), bounds.bottom_left()),
            (point(0., 1.), point(0., 1.), point(0., 1.)),
        );
        path.content_mask = ContentMask { bounds: mask };
        path.scale(2.)
    }

    fn pixels(x: f32, y: f32, width: f32, height: f32) -> Bounds<Pixels> {
        Bounds {
            origin: point(px(x), px(y)),
            size: size(px(width), px(height)),
        }
    }

    #[test]
    fn path_atlas_fits_a_batch_and_grows_with_it() {
        let frame = device(2480, 1642);
        // The first batch — an agent composer's context ring — takes one step.
        assert_eq!(
            path_atlas_resize(None, device(28, 28), frame, false),
            Some(device(256, 256))
        );
        // A batch the textures fit keeps them.
        assert_eq!(
            path_atlas_resize(Some(device(256, 512)), device(10, 478), frame, false),
            None
        );
        // A larger one grows them, keeping what they fit: alternately wide and tall batches
        // don't remake them every frame.
        assert_eq!(
            path_atlas_resize(Some(device(256, 512)), device(1662, 286), frame, false),
            Some(device(1792, 512))
        );
        assert_eq!(
            path_atlas_resize(Some(device(1792, 256)), device(200, 900), frame, false),
            Some(device(1792, 1024))
        );
        // Never larger than the frame, whose sides aren't multiples of the step.
        assert_eq!(
            path_atlas_resize(None, device(2470, 1640), frame, false),
            Some(frame)
        );
        // Never zero-sized.
        assert_eq!(
            path_atlas_resize(None, device(1, 1), device(1, 1), false),
            Some(device(1, 1))
        );
    }

    #[test]
    fn path_atlas_shrinks_once_too_large_for_a_while() {
        let frame = device(2480, 1642);
        assert_eq!(
            path_atlas_resize(Some(frame), device(28, 28), frame, false),
            None
        );
        assert_eq!(
            path_atlas_resize(Some(frame), device(28, 28), frame, true),
            Some(device(256, 256))
        );
        // A batch using more than half of them keeps them.
        assert_eq!(
            path_atlas_resize(Some(frame), device(2000, 1500), frame, true),
            None
        );
        // The window got smaller than the textures.
        assert_eq!(
            path_atlas_resize(Some(frame), device(300, 300), device(800, 600), true),
            Some(device(512, 512))
        );
    }

    #[test]
    fn paths_region_is_the_clipped_paths_inside_the_frame() {
        let frame = device(2480, 1642);
        let everywhere = pixels(0., 0., 10_000., 10_000.);
        // Two paths: their union, in device pixels, rounded out to whole pixels.
        let paths = [
            path(pixels(10.25, 20., 7., 7.), everywhere),
            path(pixels(100., 300.5, 20., 10.), everywhere),
        ];
        assert_eq!(
            paths_region(&paths, frame),
            Some(Bounds {
                origin: point(DevicePixels(20), DevicePixels(40)),
                size: device(220, 581),
            })
        );
        // Clipped by its content mask, and by the frame.
        let clipped = [path(
            pixels(1000., 700., 500., 500.),
            pixels(1100., 0., 50., 10_000.),
        )];
        assert_eq!(
            paths_region(&clipped, frame),
            Some(Bounds {
                origin: point(DevicePixels(2200), DevicePixels(1400)),
                size: device(100, 242),
            })
        );
        // Masked out entirely, or off the frame: nothing to draw.
        let hidden = [path(
            pixels(10., 10., 20., 20.),
            pixels(500., 500., 10., 10.),
        )];
        assert_eq!(paths_region(&hidden, frame), None);
        let off_frame = [path(pixels(-100., -100., 20., 20.), everywhere)];
        assert_eq!(paths_region(&off_frame, frame), None);
        assert_eq!(paths_region(&[], frame), None);
    }
}

/// Flux patch (memory report): run from `vendor/gpui` with `cargo test --lib --features
/// test-support,runtime_shaders graphics_memory_tests`.
#[cfg(test)]
mod graphics_memory_tests {
    use super::*;

    /// The pool counts the bytes of every buffer alive — handed out or kept —, and forgets those
    /// it drops: the kept ones when it grows, an old-size one given back after.
    #[test]
    fn instance_buffers_are_counted_while_alive() {
        let Some(device) = metal::Device::system_default() else {
            return;
        };
        const MB: usize = 1024 * 1024;
        let mut pool = InstanceBufferPool::default();
        let first = pool.acquire(&device);
        let second = pool.acquire(&device);
        assert_eq!(pool.live_bytes, 4 * MB);
        pool.release(first);
        assert_eq!(pool.live_bytes, 4 * MB, "a kept buffer is still alive");
        pool.reset(4 * MB);
        assert_eq!(
            pool.live_bytes,
            2 * MB,
            "the kept one went, the one in a frame stays"
        );
        pool.release(second);
        assert_eq!(pool.live_bytes, 0, "an old-size buffer is dropped");
        let third = pool.acquire(&device);
        assert_eq!(pool.live_bytes, 4 * MB);
        pool.release(third);
        let again = pool.acquire(&device);
        assert_eq!(pool.live_bytes, 4 * MB, "a kept buffer is handed out again");
        pool.release(again);
    }

    #[test]
    fn graphics_memory_sums_by_purpose() {
        let texture = |purpose, bytes| GraphicsTexture {
            purpose,
            width: 1,
            height: 1,
            bytes,
        };
        let memory = GraphicsMemory {
            textures: vec![
                texture(GraphicsPurpose::Frame, 10),
                texture(GraphicsPurpose::Frame, 10),
                texture(GraphicsPurpose::MonochromeAtlas, 3),
            ],
            shared: vec![texture(GraphicsPurpose::InstanceBuffer, 100)],
            ..GraphicsMemory::default()
        };
        assert_eq!(
            memory.bytes(None),
            23,
            "the shared buffers aren't the window's"
        );
        assert_eq!(memory.bytes(Some(GraphicsPurpose::Frame)), 20);
        assert_eq!(memory.bytes(Some(GraphicsPurpose::PathAtlas)), 0);
    }
}
