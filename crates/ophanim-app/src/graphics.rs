//! The graphics card's part of Cell and Clay: draws the bodies of the things in the room, lit,
//! into a picture as large as the canvas. See `lit.wgsl` for how.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex, PoisonError};

use eframe::egui_wgpu::{self, CallbackResources, CallbackTrait, RenderState, ScreenDescriptor};
use eframe::wgpu::{self, TextureFormat as Format, util::DeviceExt as _};

const INKS: Format = Format::Rgba8Unorm;
const FACES: Format = Format::Rg16Float;
const NEARS: Format = Format::R32Float;
/// Where on what a thing is made of each pixel is.
const SKINS: Format = Format::Rg32Float;
const DEPTH: Format = Format::Depth32Float;
/// Where a corner is, what it faces, its ink, its place among all things that on its skin, and how
/// slim it is.
const CORNER: u64 = 44;
/// Two matrices of three columns, then the rest, each four bytes and in rows of 16.
const VIEW: usize = 128;
/// How far aside and down light goes on its way to the viewer's side, for each millimetre:
/// `LIGHT` in `lit.wgsl` the other way round, by its last part.
const SLANT: [f64; 2] = [-0.485 / 0.63, -0.606 / 0.63];
/// The picture of what the light meets has this many times as many pixels along each side as
/// the canvas, and no more than so many.
const CASTS: f64 = 1.25;
const MOST_CASTS: u32 = 4096;

/// All that's lit now, as the card takes it.
#[derive(Debug, Default, Clone)]
pub struct Bodies {
    /// Another number for each, so that nothing is drawn again that's the same.
    pub number: u64,
    pub solid: Vec<u8>,
    /// What's only partly there, as its ink's last part tells.
    pub partly: Vec<u8>,
    pub glass: Vec<u8>,
}

impl Bodies {
    /// `from` is where what the thing is made of begins.
    pub fn add(
        to: &mut Vec<u8>,
        corner: &ophanim_core::solid::Corner,
        from: [f32; 2],
        ink: [u8; 4],
        order: f32,
    ) {
        for v in corner.at.iter().chain(&corner.faces) {
            to.extend(v.to_le_bytes());
        }
        to.extend(ink);
        to.extend(order.to_le_bytes());
        for (at, from) in corner.skin.into_iter().zip(from) {
            to.extend((at + from).to_le_bytes());
        }
        to.extend(corner.slim.to_le_bytes());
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

    /// The part of the drawing that the light has to be known for, as it's seen from where it
    /// comes from: left, top, and one by its width and height. `ends` are what's farthest and
    /// nearest of all that's lit, and what's around it from there.
    fn casts(&self, ends: &Ends) -> [f64; 4] {
        let [wide, high] = self.size.map(f64::from);
        let corners = [(0.0, 0.0), (wide, 0.0), (0.0, high), (wide, high)];
        let mut seen = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
        for (x, y) in corners {
            let m = &self.back;
            let [a, b, c] = [0, 3, 6].map(|i| m[i] * x + m[i + 1] * y + m[i + 2]);
            for near in ends.near {
                for (i, v) in [a / c, b / c].into_iter().enumerate() {
                    let v = v - SLANT[i] * near;
                    seen[i] = seen[i].min(v);
                    seen[i + 2] = seen[i + 2].max(v);
                }
            }
        }
        let least = [0, 1].map(|i| seen[i].max(ends.around[i]));
        let size = [0, 1].map(|i| (seen[i + 2].min(ends.around[i + 2]) - least[i]).max(1.0));
        [least[0], least[1], 1.0 / size[0], 1.0 / size[1]]
    }

    fn bytes(&self, is_linear: bool, casts: [f64; 4]) -> [u8; VIEW] {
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
        all[27] = f32::from(u8::from(is_linear));
        for (to, v) in all[28..].iter_mut().zip(casts) {
            *to = v as f32;
        }
        let mut bytes = [0; VIEW];
        for (to, v) in bytes.chunks_exact_mut(4).zip(all) {
            to.copy_from_slice(&v.to_le_bytes());
        }
        bytes
    }
}

/// Where all that's lit ends, millimetres.
#[derive(Debug, Clone, Copy)]
struct Ends {
    /// Farthest and nearest.
    near: [f64; 2],
    /// Left, top, right and bottom, as seen from where the light comes from.
    around: [f64; 4],
}

impl Ends {
    fn of<'a>(corners: impl Iterator<Item = &'a [u8]>) -> Self {
        let mut ends = Self {
            near: [0.0; 2],
            around: [f64::MAX, f64::MAX, f64::MIN, f64::MIN],
        };
        for corner in corners {
            let [x, y, near] = [0, 4, 8].map(|at| {
                let bytes = std::array::from_fn(|i| corner[at + i]);
                f64::from(f32::from_le_bytes(bytes))
            });
            ends.near = [ends.near[0].min(near), ends.near[1].max(near)];
            for (i, v) in [x, y].into_iter().enumerate() {
                let v = v - SLANT[i] * near;
                ends.around[i] = ends.around[i].min(v);
                ends.around[i + 2] = ends.around[i + 2].max(v);
            }
        }
        ends
    }
}

struct Targets {
    size: [u32; 2],
    seen: [wgpu::TextureView; 4],
    depth: wgpu::TextureView,
    /// How near what the light meets first is.
    casts: wgpu::TextureView,
    /// What's lit, and the same smoothed.
    lit: [wgpu::TextureView; 2],
    reads_seen: wgpu::BindGroup,
    reads_lit: [wgpu::BindGroup; 2],
}

struct Pipelines {
    /// Of what's all there, and what's only partly there: that's slower.
    cast: [wgpu::RenderPipeline; 2],
    body: [wgpu::RenderPipeline; 2],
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
    compares: wgpu::Sampler,
    view: wgpu::Buffer,
    reads_view: wgpu::BindGroup,
    is_linear: bool,
    targets: Option<Targets>,
    /// Of the bodies with this number.
    corners: Option<(u64, [wgpu::Buffer; 3], [u32; 3], Ends)>,
    /// What's in the targets now.
    drawn: Option<(u64, Sight)>,
    /// How long it takes, if it can tell.
    clock: Option<Clock>,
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
    if ![INKS, FACES, NEARS, SKINS].into_iter().all(can) {
        return false;
    }
    // What a driver doesn't take must not end the app: it's lines only then.
    let scope = render
        .device
        .push_error_scope(wgpu::ErrorFilter::Validation);
    let mut card = Card::new(&render.device, render.target_format);
    let mut failed = std::pin::pin!(scope.pop());
    let mut context = std::task::Context::from_waker(std::task::Waker::noop());
    // It's known at once, but for the web.
    if let std::task::Poll::Ready(Some(why)) = failed.as_mut().poll(&mut context) {
        tracing::warn!("no shaders: {why}");
        return false;
    }
    card.clock = Clock::new(&render.device, &render.queue);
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

/// Pictures whose times are kept: a second or two of something that moves.
const TIMED: usize = 60;

/// Asks the card how long it takes, one picture at a time.
struct Clock {
    marks: wgpu::QuerySet,
    /// Where it writes them, and where they're read.
    buffers: [wgpu::Buffer; 2],
    /// The last ones aren't read yet.
    is_busy: Arc<AtomicBool>,
    taken: Arc<Mutex<Taken>>,
    /// Nanoseconds between two of its ticks.
    tick: f64,
}

/// How long the last pictures of one kind took.
#[derive(Debug, Default)]
struct Taken {
    is_clay: bool,
    size: [u32; 2],
    /// Milliseconds.
    times: std::collections::VecDeque<f64>,
}

impl Clock {
    /// `None` when the card has no clock.
    fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        if !device.features().contains(wgpu::Features::TIMESTAMP_QUERY) {
            return None;
        }
        let buffer = |usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("lit times"),
                size: 16,
                usage,
                mapped_at_creation: false,
            })
        };
        Some(Self {
            marks: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("lit times"),
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            }),
            buffers: [
                buffer(wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC),
                buffer(wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST),
            ],
            is_busy: Arc::default(),
            taken: Arc::default(),
            tick: f64::from(queue.get_timestamp_period()),
        })
    }

    /// Reads what was marked once the card has done it.
    fn read(&self, encoder: &mut wgpu::CommandEncoder, sight: Sight) {
        let [written, read] = &self.buffers;
        encoder.resolve_query_set(&self.marks, 0..2, written, 0);
        encoder.copy_buffer_to_buffer(written, 0, read, 0, 16);
        self.is_busy.store(true, Ordering::Relaxed);
        let (is_busy, taken) = (Arc::clone(&self.is_busy), Arc::clone(&self.taken));
        let (buffer, tick) = (read.clone(), self.tick);
        encoder.map_buffer_on_submit(read, wgpu::MapMode::Read, .., move |done| {
            // If it fails once, it isn't asked again.
            if done.is_err() {
                return;
            }
            let mut marks = [0; 2];
            if let Ok(bytes) = buffer.get_mapped_range(..) {
                for (mark, bytes) in marks.iter_mut().zip(bytes.chunks_exact(8)) {
                    *mark = bytes.try_into().map_or(0, u64::from_le_bytes);
                }
            }
            buffer.unmap();
            is_busy.store(false, Ordering::Relaxed);
            // Some cards start again from 0 now and then.
            let Some(ticks) = marks[1].checked_sub(marks[0]).filter(|t| *t > 0) else {
                return;
            };
            let mut taken = taken.lock().unwrap_or_else(PoisonError::into_inner);
            if (taken.is_clay, taken.size) != (sight.is_clay, sight.size) {
                *taken = Taken {
                    is_clay: sight.is_clay,
                    size: sight.size,
                    ..Taken::default()
                };
            }
            if taken.times.len() >= TIMED {
                taken.times.pop_front();
            }
            taken.times.push_back(ticks as f64 * tick / 1e6);
        });
    }
}

/// How long the card takes for Cell or Clay, for the report.
pub fn speed(render: &RenderState) -> Option<String> {
    let renderer = render.renderer.read();
    let clock = renderer.callback_resources.get::<Card>()?.clock.as_ref()?;
    let taken = clock.taken.lock().unwrap_or_else(PoisonError::into_inner);
    let mut times: Vec<f64> = taken.times.iter().copied().collect();
    times.sort_by(f64::total_cmp);
    let (middle, most) = (times.get(times.len() / 2)?, times.last()?);
    let name = if taken.is_clay { "Clay" } else { "Cell" };
    let [wide, high] = taken.size;
    Some(format!(
        "{name}, {wide} × {high} pixels: {middle:.1} ms, {most:.1} ms at most, of the last {}",
        times.len()
    ))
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
            layout(&[
                texture_entry(0, false),
                texture_entry(1, false),
                texture_entry(2, false),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Depth,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
                    count: None,
                },
                texture_entry(5, false),
            ]),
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
            compares: device.create_sampler(&wgpu::SamplerDescriptor {
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                compare: Some(wgpu::CompareFunction::Less),
                ..Default::default()
            }),
            layouts,
            view,
            reads_view,
            is_linear: window.is_srgb(),
            targets: None,
            corners: None,
            drawn: None,
            clock: None,
        }
    }

    fn targets(&mut self, device: &wgpu::Device, size: [u32; 2]) {
        if self.targets.as_ref().is_some_and(|t| t.size == size) {
            return;
        }
        let textured = |format, size| {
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
        let texture = |format| textured(format, size);
        let most = device.limits().max_texture_dimension_2d.min(MOST_CASTS);
        let of_casts = size.map(|v| ((f64::from(v) * CASTS) as u32).clamp(1, most));
        let casts = textured(DEPTH, of_casts);
        let seen = [INKS, FACES, NEARS, SKINS].map(texture);
        let lit = [INKS, INKS].map(texture);
        let [inks, faces, nears, skins] = &seen;
        let entries: Vec<_> = (0..)
            .zip([inks, faces, nears, &casts].map(wgpu::BindingResource::TextureView))
            .chain([
                (4, wgpu::BindingResource::Sampler(&self.compares)),
                (5, wgpu::BindingResource::TextureView(skins)),
            ])
            .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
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
            casts,
            lit,
            reads_seen,
            reads_lit,
        });
        self.drawn = None;
    }

    /// Draws the bodies into its targets, if they aren't there already. It's sent to the card at
    /// once: egui drops what it was given if the window has no room for a picture just then, as
    /// when it opens, and the bodies would be taken for drawn.
    fn draw(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        bodies: &Bodies,
        sight: Sight,
        is_linear: bool,
    ) {
        self.targets(device, sight.size);
        if self.drawn == Some((bodies.number, sight)) {
            return;
        }
        if self.corners.as_ref().map(|c| c.0) != Some(bodies.number) {
            // More than fits in one ends the app; as many whole triangles as do are drawn.
            let triangle = CORNER as usize * 3;
            let most = usize::try_from(device.limits().max_buffer_size).unwrap_or(usize::MAX);
            let most = most / triangle * triangle;
            let of =
                [&bodies.solid, &bodies.partly, &bodies.glass].map(|b| &b[..b.len().min(most)]);
            let buffers = of.map(|bytes| {
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("lit"),
                    // One with nothing in it can't be made.
                    contents: if bytes.is_empty() { &[0; 32] } else { bytes },
                    usage: wgpu::BufferUsages::VERTEX,
                })
            });
            let many = of.map(|bytes| (bytes.len() as u64 / CORNER) as u32);
            let lit = of[..2].iter().flat_map(|b| b.chunks_exact(CORNER as usize));
            self.corners = Some((bodies.number, buffers, many, Ends::of(lit)));
        }
        let (Some(targets), Some((_, buffers, many, ends))) = (&self.targets, &self.corners) else {
            return;
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        let view = sight.bytes(is_linear, sight.casts(ends));
        queue.write_buffer(&self.view, 0, &view);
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
        let depth = |view, load| {
            Some(wgpu::RenderPassDepthStencilAttachment {
                view,
                depth_ops: Some(wgpu::Operations {
                    load,
                    store: wgpu::StoreOp::Store,
                }),
                stencil_ops: None,
            })
        };
        let clock = self.clock.as_ref();
        let clock = clock.filter(|c| !c.is_busy.load(Ordering::Relaxed));
        // One mark before the first pass and one after the last that's always there.
        let mark = |start, end| {
            clock.map(|clock| wgpu::RenderPassTimestampWrites {
                query_set: &clock.marks,
                beginning_of_pass_write_index: start,
                end_of_pass_write_index: end,
            })
        };
        let mut pass = |colors: &[Option<wgpu::RenderPassColorAttachment<'_>>], depth, marks| {
            encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("lit"),
                    color_attachments: colors,
                    depth_stencil_attachment: depth,
                    timestamp_writes: marks,
                    ..Default::default()
                })
                .forget_lifetime()
        };
        let p = &self.pipelines;
        let both = |pass: &mut wgpu::RenderPass<'_>, by: &[wgpu::RenderPipeline; 2]| {
            for (i, pipeline) in by.iter().enumerate().filter(|(i, _)| many[*i] > 0) {
                pass.set_pipeline(pipeline);
                pass.set_vertex_buffer(0, buffers[i].slice(..));
                pass.draw(0..many[i], 0..1);
            }
        };
        {
            let casts = depth(&targets.casts, wgpu::LoadOp::Clear(0.0));
            let mut pass = pass(&[], casts, mark(Some(0), None));
            pass.set_bind_group(0, &self.reads_view, &[]);
            both(&mut pass, &p.cast);
        };
        {
            let seen = [0, 1, 2, 3].map(|i| onto(&targets.seen[i], clear));
            let mut pass = pass(&seen, depth(&targets.depth, wgpu::LoadOp::Clear(0.0)), None);
            pass.set_bind_group(0, &self.reads_view, &[]);
            both(&mut pass, &p.body);
        };
        {
            let mut pass = pass(&[onto(&targets.lit[0], clear)], None, None);
            pass.set_pipeline(&p.light);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_bind_group(1, &targets.reads_seen, &[]);
            pass.draw(0..3, 0..1)
        };
        {
            let mut pass = pass(&[onto(&targets.lit[1], clear)], None, mark(None, Some(1)));
            pass.set_pipeline(&p.blur);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_bind_group(1, &targets.reads_seen, &[]);
            pass.set_bind_group(2, &targets.reads_lit[0], &[]);
            pass.draw(0..3, 0..1)
        };
        if many[2] > 0 {
            let to = &targets.lit[1];
            let mut pass = pass(
                &[onto(to, keep)],
                depth(&targets.depth, wgpu::LoadOp::Load),
                None,
            );
            pass.set_pipeline(&p.glass);
            pass.set_bind_group(0, &self.reads_view, &[]);
            pass.set_vertex_buffer(0, buffers[2].slice(..));
            pass.draw(0..many[2], 0..1);
        }
        if let Some(clock) = clock {
            clock.read(&mut encoder, sight);
        }
        queue.submit([encoder.finish()]);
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
                0 => Float32x3, 1 => Float32x3, 2 => Unorm8x4, 3 => Float32, 4 => Float32x2, 5 => Float32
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
                fragment: (stages[0] != stages[1]).then(|| wgpu::FragmentState {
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
        let seen = [INKS, FACES, NEARS, SKINS].map(|f| target(f, None));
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
            // Only how near it is.
            cast: [["casting"; 2], ["casting_partly", "cast_partly"]]
                .map(|stages| make(stages, true, [true, false, false], &[], Some(true))),
            body: ["surface", "surface_partly"].map(|stage| {
                let stages = ["body", stage];
                make(stages, true, [true, false, false], &seen, Some(true))
            }),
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
        _: &mut wgpu::CommandEncoder,
        kept: &mut CallbackResources,
    ) -> Vec<wgpu::CommandBuffer> {
        if let Some(card) = kept.get_mut::<Card>() {
            let sight = self.sight.scaled(self.part);
            let is_linear = card.is_linear;
            card.draw((device, queue), &self.bodies, sight, is_linear);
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
    card.draw((device, queue), bodies, sight, false);
    let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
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

#[cfg(test)]
mod tests {
    use super::*;
    use wgpu::naga;

    #[test]
    fn the_shaders_are_sound() {
        let module = match naga::front::wgsl::parse_str(include_str!("lit.wgsl")) {
            Ok(module) => module,
            Err(why) => panic!("{}", why.emit_to_string(include_str!("lit.wgsl"))),
        };
        let mut validator = naga::valid::Validator::new(
            naga::valid::ValidationFlags::all(),
            naga::valid::Capabilities::empty(),
        );
        validator.validate(&module).unwrap();
        // What it's given is as long as it reads.
        let view = module
            .types
            .iter()
            .find(|(_, t)| t.name.as_deref() == Some("View"));
        let naga::TypeInner::Struct { span, .. } = view.unwrap().1.inner else {
            panic!("a view is a struct");
        };
        assert_eq!(span as usize, VIEW);
    }

    #[test]
    fn light_comes_from_one_place() {
        let [x, y] = SLANT.map(|v| v * 0.63);
        let light = format!("const LIGHT = vec3f({x:.3}, {y:.3}, 0.63);");
        assert!(include_str!("lit.wgsl").contains(&light));
    }

    #[test]
    fn all_that_shows_is_within_what_the_light_meets() {
        let back = [2.0, 0.0, -100.0, 0.0, 2.0, -900.0, 0.0, 0.0, 1.0];
        let sight = Sight {
            there: back,
            back,
            size: [800, 600],
            is_clay: false,
        };
        let ends = Ends {
            near: [0.0, 500.0],
            around: [-1e6, -1e6, 1e6, 1e6],
        };
        let [left, top, wide, high] = sight.casts(&ends);
        for (x, y, near) in [(-100.0, -900.0, 0.0), (1500.0, 300.0, 500.0)] {
            let [x, y] = [x - SLANT[0] * near, y - SLANT[1] * near];
            assert!((0.0..=1.0).contains(&((x - left) * wide)));
            assert!((0.0..=1.0).contains(&((y - top) * high)));
        }
    }
}
