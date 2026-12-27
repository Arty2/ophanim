//! The graphics card's part of Cell and Clay: draws the bodies of the things in the room, lit,
//! into a picture as large as the canvas. See `lit.wgsl` for how.

use std::sync::Arc;
use std::sync::mpsc::{Receiver, channel};

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu::{self, TextureFormat as Format, util::DeviceExt as _};

const INKS: Format = Format::Rgba8Unorm;
const FACES: Format = Format::Rg16Float;
const NEARS: Format = Format::R32Float;
const DEPTH: Format = Format::Depth32Float;
/// Where a corner is, what it faces, its ink and its place among all things.
const CORNER: u64 = 32;
/// Two matrices of three columns, then the rest, each four bytes and in rows of 16.
const VIEW: usize = 128;

/// All that's lit now, as the card takes it.
#[derive(Debug, Default)]
pub struct Bodies {
    /// Another number for each, so that nothing is drawn again that's the same.
    pub number: u64,
    pub solid: Vec<u8>,
    pub glass: Vec<u8>,
}

impl Bodies {
    pub fn add(to: &mut Vec<u8>, corner: &ophanim_core::solid::Corner, ink: [u8; 4], order: f32) {
        for v in corner.at.iter().chain(&corner.faces) {
            to.extend(v.to_le_bytes());
        }
        to.extend(ink);
        to.extend(order.to_le_bytes());
    }
}

/// From where it's seen, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sight {
    /// From the drawing to pixels from the top left, row by row, and back.
    pub there: [f64; 9],
    pub back: [f64; 9],
    pub size: [u32; 2],
    pub is_clay: bool,
    pub pose: u64,
}

impl Sight {
    /// With only so much of the pixels.
    fn scaled(mut self, by: f64) -> Self {
        if by == 1.0 {
            return self;
        }
        let was = self.size;
        self.size = was.map(|v| ((f64::from(v) * by).round() as u32).max(1));
        let k = [0, 1].map(|i| f64::from(self.size[i]) / f64::from(was[i]));
        for i in 0..3 {
            self.there[i] *= k[0];
            self.there[3 + i] *= k[1];
            self.back[3 * i] /= k[0];
            self.back[3 * i + 1] /= k[1];
        }
        self
    }

    fn bytes(&self, is_linear: bool) -> [u8; VIEW] {
        let mut all = [0.0_f32; VIEW / 4];
        for (from, m) in [(0, &self.there), (12, &self.back)] {
            for (i, v) in m.iter().enumerate() {
                // By columns there, each with a gap.
                all[from + i % 3 * 4 + i / 3] = *v as f32;
            }
        }
        all[24] = self.size[0] as f32;
        all[25] = self.size[1] as f32;
        all[26] = f32::from(u8::from(self.is_clay));
        all[27] = (self.pose % 61) as f32;
        all[28] = f32::from(u8::from(is_linear));
        let mut bytes = [0; VIEW];
        for (to, v) in bytes.chunks_exact_mut(4).zip(all) {
            to.copy_from_slice(&v.to_le_bytes());
        }
        bytes
    }
}

struct Targets {
    size: [u32; 2],
    seen: [wgpu::TextureView; 3],
    depth: wgpu::TextureView,
    /// What's lit, and the same smoothed.
    lit: [wgpu::TextureView; 2],
    reads_seen: wgpu::BindGroup,
    reads_lit: [wgpu::BindGroup; 2],
}

struct Pipelines {
    body: wgpu::RenderPipeline,
    light: wgpu::RenderPipeline,
    blur: wgpu::RenderPipeline,
    glass: wgpu::RenderPipeline,
    /// Into the window, and into a picture that's exported.
    show: [wgpu::RenderPipeline; 2],
}

/// What's made once and kept on the card.
struct Card {
    pipelines: Pipelines,
    layouts: [wgpu::BindGroupLayout; 3],
    sampler: wgpu::Sampler,
    view: wgpu::Buffer,
    reads_view: wgpu::BindGroup,
    is_linear: bool,
    targets: Option<Targets>,
    /// Of the bodies with this number.
    corners: Option<(u64, [wgpu::Buffer; 2], [u32; 2])>,
    /// What's in the targets now.
    drawn: Option<(u64, Sight)>,
}

/// Whether the card can do it, and has it ready. One that isn't a real card draws everything
/// slowly.
pub fn start(render: &RenderState) -> bool {
    let is_slow = render.adapter.get_info().device_type == wgpu::DeviceType::Cpu;
    // For trying it out where there's no card.
    let is_wanted = cfg!(debug_assertions) || std::env::var_os("OPHANIM_SLOW_CARD").is_some();
    if is_slow && !is_wanted {
        return false;
    }
    let can = |format: Format| {
        let usages = render
            .adapter
            .get_texture_format_features(format)
            .allowed_usages;
        usages
            .contains(wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING)
    };
    if ![INKS, FACES, NEARS].into_iter().all(can) {
        return false;
    }
    // What a driver doesn't take must not end the app: it's lines only then.
    let scope = render
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let card = Card::new(&render.device, render.target_format);
    let mut failed = std::pin::pin!(scope.pop());
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    // It's known at once, but for the web.
    if let std::task::Poll::Ready(Some(why)) = failed.as_mut().poll(&mut context) {
        tracing::warn!("no shaders: {why}");
        return false;
    }
    render.renderer.write().callback_resources.insert(card);
    true
}

fn texture_entry(binding: u32, filterable: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn target(format: Format, blend: Option<wgpu::BlendState>) -> Option<wgpu::ColorTargetState> {
    Some(wgpu::ColorTargetState {
        format,
        blend,
        write_mask: wgpu::ColorWrites::ALL,
    })
}

impl Card {
    fn new(device: &wgpu::Device, window: Format) -> Self {
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("lit"),
                entries,
            })
        };
        let layouts = [
            layout(&[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }]),
            layout(&[0, 1, 2].map(|i| texture_entry(i, false))),
            layout(&[
                texture_entry(0, true),
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ]),
        ];
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("lit view"),
            size: VIEW as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let reads_view = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lit view"),
            layout: &layouts[0],
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: view.as_entire_binding(),
            }],
        });
        Self {
            pipelines: Pipelines::new(device, &layouts, window),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
            layouts,
            view,
            reads_view,
            is_linear: window.is_srgb(),
            targets: None,
            corners: None,
            drawn: None,
        }
    }

    fn targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let texture = |format| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("lit"),
                size: extent(size),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            texture.create_view(&wgpu::TextureViewDescriptor::default())
        };
        let seen = [INKS, FACES, NEARS].map(texture);
        let lit = [INKS, INKS].map(texture);
        let entries: Vec<_> = (0..)
            .zip(&seen)
            .map(|(binding, view)| wgpu::BindGroupEntry {
                binding,
                resource: wgpu::BindingResource::TextureView(view),
            })
            .collect();
        let reads_seen = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("lit"),
            layout: &self.layouts[1],
            entries: &entries,
        });
        let reads_lit = [0, 1].map(|i| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lit"),
                layout: &self.layouts[2],
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&lit[i]),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(&self.sampler),
                    },
                ],
            })
        });
        self.targets = Some(Targets {
            size,
            seen,
            depth: texture(DEPTH),
            lit,
            reads_seen,
            reads_lit,
        });
        self.drawn = None;
    }

    /// Draws the bodies into its targets, if they aren't there already.
    fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        encoder: &mut wgpu::CommandEncoder,
        bodies: &Bodies,
        sight: Sight,
        is_linear: bool,
    ) {
        self.targets(device, sight.size);
        if self.drawn == Some((bodies.number, sight)) {
            return;
        }
        queue.write_buffer(&self.view, 0, &sight.bytes(is_linear));
        if self.corners.as_ref().map(|c| c.0) != Some(bodies.number) {
            // More than fits in one ends the app; as many whole triangles as do are drawn.
            let triangle = CORNER as usize * 3;
            let most = usize::try_from(device.limits().max_buffer_size).unwrap_or(usize::MAX);
            let most = most / triangle * triangle;
            let of = [&bodies.solid, &bodies.glass].map(|b| &b[..b.len().min(most)]);
            let buffers = of.map(|bytes| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("lit"),
                    // One with nothing in it can't be made.
                    contents: if bytes.is_empty() { &[0; 32] } else { bytes },
                    usage: wgpu::BufferUsages::VERTEX,
                })
            });
            let many = of.map(|bytes| (bytes.len() as u64 / CORNER) as u32);
            self.corners = Some((bodies.number, buffers, many));
        }
        let (Some(targets), Some((_, buffers, many))) = (&self.targets, &self.corners) else {
            return;
        };
        let clear = wgpu::Operations {
            load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
            store: wgpu::StoreOp::Store,
        };
        let keep = wgpu::Operations {
            load: wgpu::LoadOp::Load,
            store: wgpu::StoreOp::Store,
        };
        let onto = |view, ops| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops,
            })
        };
        let depth = |load| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view: &targets.depth,
                depth_ops: Some(wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            })
        };
        let mut pass = |colors: &[Option<wgpu::RenderPassColorAttachment<'_>>], depth| {
            encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lit"),
                    color_attachments: colors,
                    depth_stencil_attachment: depth,
                    ..Default::default()
                })
                .forget_lifetime()
        };
        let p = &self.pipelines;
        {
            let seen = [0, 1, 2].map(|i| onto(&targets.seen[i], clear));
            let mut pass = pass(&seen, depth(wgpu::LoadOp::Clear(0.0)));
            pass.set_pipeline(&p.body);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_vertex_buffer(0, buffers[0].slice(..));
            pass.draw(0..many[0], 0..1)
        };
        {
            let mut pass = pass(&[onto(&targets.lit[0], clear)], None);
            pass.set_pipeline(&p.light);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_bind_group(1, &targets.reads_seen, &[]);
            pass.draw(0..3, 0..1)
        };
        {
            let mut pass = pass(&[onto(&targets.lit[1], clear)], None);
            pass.set_pipeline(&p.blur);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_bind_group(1, &targets.reads_seen, &[]);
            pass.set_bind_group(2, &targets.reads_lit[0], &[]);
            pass.draw(0..3, 0..1)
        };
        if many[1] > 0 {
            let to = &targets.lit[1];
            let mut pass = pass(&[onto(to, keep)], depth(wgpu::LoadOp::Load));
            pass.set_pipeline(&p.glass);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_vertex_buffer(0, buffers[1].slice(..));
            pass.draw(0..many[1], 0..1);
        }
        self.drawn = Some((bodies.number, sight));
    }

    /// Shows what was drawn, all over where it goes.
    fn show(&self, pass: &mut wgpu::RenderPass<'static>, is_window: bool) {
        let (Some(targets), true) = (&self.targets, self.drawn.is_some()) else {
            return;
        };
        pass.set_pipeline(&self.pipelines.show[usize::from(!is_window)]);
        pass.set_bind_group(0, &self.reads_view, &[]);
        pass.set_bind_group(2, &targets.reads_lit[1], &[]);
        pass.draw(0..3, 0..1);
    }
}

fn extent([width, height]: [u32; 2]) -> wgpu::Extent3d {
    wgpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    }
}

impl Pipelines {
    fn new(device: &wgpu::Device, layouts: &[wgpu::BindGroupLayout; 3], window: Format) -> Self {
        let module = device.create_shader_module(wgpu::include_wgsl!("lit.wgsl"));
        let corner = Some(wgpu::VertexBufferLayout {
            array_stride: CORNER,
            step_mode: wgpu::VertexStepMode::Vertex,
            attributes: &wgpu::vertex_attr_array![
                0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32
            ],
        });
        let over = Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING);
        let make = |stages: [&str; 2],
                    has_corners: bool,
                    groups: [bool; 3],
                    targets: &[Option<wgpu::ColorTargetState>],
                    depth: Option<bool>| {
            let groups: Vec<_> = (0..3)
                .map(|i| groups[i].then(|| &layouts[i]))
                .take(1 + (0..3).rfind(|i| groups[*i]).unwrap_or(0))
                .collect();
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("lit"),
                bind_group_layouts: &groups,
                immediate_size: 0,
            });
            device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some(stages[1]),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some(stages[0]),
                    compilation_options: Default::default(),
                    buffers: if has_corners {
                        std::slice::from_ref(&corner)
                    } else {
                        &[]
                    },
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some(stages[1]),
                    compilation_options: Default::default(),
                    targets,
                }),
                primitive: wgpu::PrimitiveState::default(),
                depth_stencil: depth.map(|writes| wgpu::DepthStencilState {
                    format: DEPTH,
                    depth_write_enabled: Some(writes),
                    depth_compare: Some(wgpu::CompareFunction::GreaterEqual),
                    stencil: wgpu::StencilState::default(),
                    bias: wgpu::DepthBiasState::default(),
                }),
                multisample: wgpu::MultisampleState::default(),
                multiview_mask: None,
                cache: None,
            })
        };
        let lit = [target(INKS, None)];
        let seen = [INKS, FACES, NEARS].map(|f| target(f, None));
        let show = |format| {
            let stages = ["window", "show"];
            make(
                stages,
                false,
                [true, false, true],
                &[target(format, over)],
                None,
            )
        };
        Self {
            body: make(
                ["body", "surface"],
                true,
                [true, false, false],
                &seen,
                Some(true),
            ),
            light: make(["whole", "light"], false, [true, true, false], &lit, None),
            blur: make(["whole", "blur"], false, [true, true, true], &lit, None),
            glass: make(
                ["body", "glass"],
                true,
                [true, false, false],
                &[target(INKS, over)],
                Some(false),
            ),
            show: [show(window), show(INKS)],
        }
    }
}

/// Puts the bodies on the canvas.
pub struct Paint {
    pub bodies: Arc<Bodies>,
    pub sight: Sight,
    /// Of all pixels, how many are worked out, along each side.
    pub part: f64,
}

impl CallbackTrait for Paint {
    fn prepare(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        _: &ScreenDescriptor,
        encoder: &mut wgpu::CommandEncoder,
        kept: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(card) = kept.get_mut::<Card>() {
            let sight = self.sight.scaled(self.part);
            let is_linear = card.is_linear;
            card.draw((device, queue), encoder, &self.bodies, sight, is_linear);
        }
        Vec::new()
    }

    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        render_pass: &mut wgpu::RenderPass<'static>,
        callback_resources: &CallbackResources,
    ) {
        if let Some(card) = callback_resources.get::<Card>() {
            card.show(render_pass, true);
        }
    }
}

impl Paint {
    pub fn on(self, rect: egui::Rect) -> egui::Shape {
        egui_wgpu::Callback::new_paint_callback(rect, self).into()
    }
}

/// Draws the bodies into a picture: its pixels, once they're there, or nothing if that fails.
pub fn picture(render: &RenderState, bodies: &Bodies, sight: Sight) -> Receiver<Option<Vec<u8>>> {
    let (tx, rx) = channel();
    let (device, queue) = (&render.device, &render.queue);
    let [wide, high] = sight.size;
    let row = (wide * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let mut renderer = render.renderer.write();
    let Some(card) = renderer.callback_resources.get_mut::<Card>() else {
        return rx;
    };
    let out = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("lit picture"),
        size: extent(sight.size),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: INKS,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("lit picture"),
        size: u64::from(row) * u64::from(high),
        usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    card.draw((device, queue), &mut encoder, bodies, sight, false);
    {
        let view = out.create_view(&wgpu::TextureViewDescriptor::default());
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("lit picture"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        card.show(&mut pass, false)
    };
    // The window has another size and other bodies: what it needs is made anew.
    (card.targets, card.drawn) = (None, None);
    encoder.copy_texture_to_buffer(
        out.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(row),
                rows_per_image: None,
            },
        },
        extent(sight.size),
    );
    queue.submit([encoder.finish()]);
    let read = buffer.clone();
    buffer.map_async(wgpu::MapMode::Read, .., move |done| {
        let pixels = done.ok().and_then(|()| {
            let range = read.get_mapped_range(..).ok()?;
            let rows = range.chunks_exact(row as usize);
            Some(rows.flat_map(|r| r[..wide as usize * 4].to_vec()).collect())
        });
        // Fails only if nobody waits for it any more.
        let _ = tx.send(pixels);
    });
    rx
}
