use crate::scene::Vertex;
use glam::{Mat4, Vec3};
use image::RgbaImage;
use std::sync::Arc;
use wgpu::{util::DeviceExt, *};
use winit::window::Window;

// Reject a box only when every corner lies beyond the same clip plane.
fn intersects(vp: Mat4, origin: Vec3) -> bool {
    let mut common = 63u8;
    for x in [0., 16.] {
        for y in [0., 16.] {
            for z in [0., 16.] {
                let p = vp * (origin + Vec3::new(x, y, z)).extend(1.);
                let outside = [
                    p.x < -p.w,
                    p.x > p.w,
                    p.y < -p.w,
                    p.y > p.w,
                    p.z < 0.,
                    p.z > p.w,
                ];
                let mut mask = 0u8;
                for (i, flag) in outside.into_iter().enumerate() {
                    mask |= u8::from(flag) << i;
                }
                common &= mask;
                if common == 0 {
                    return true;
                }
            }
        }
    }
    false
}

#[test]
fn culling_keeps_near_plane_and_enclosing_sections() {
    let vp = Mat4::perspective_rh(1.13, 1.5, 0.04, 120.);
    assert!(intersects(vp, Vec3::splat(-8.)));
    assert!(intersects(vp, Vec3::new(-8., -8., -1.)));
    assert!(!intersects(vp, Vec3::new(-8., -8., 2.)));
    assert!(!intersects(vp, Vec3::new(60., 0., -16.)));
    assert!(!intersects(vp, Vec3::new(0., 0., -140.)));
}

pub struct Render {
    surface: Surface<'static>,
    config: SurfaceConfiguration,
    device: Device,
    queue: Queue,
    pipe: RenderPipeline,
    depth: TextureView,
    uniform: Buffer,
    group: BindGroup,
    meshes: Vec<(Buffer, u32)>,
    visible: Vec<bool>,
    pub backend: String,
}

fn depth(device: &Device, c: &SurfaceConfiguration) -> TextureView {
    device
        .create_texture(&TextureDescriptor {
            label: Some("depth"),
            size: Extent3d {
                width: c.width,
                height: c.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Depth32Float,
            usage: TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default())
}

fn bindings(
    device: &Device,
    queue: &Queue,
    pipe: &RenderPipeline,
    uniform: &Buffer,
    image: &RgbaImage,
) -> BindGroup {
    let texture = device.create_texture_with_data(
        queue,
        &TextureDescriptor {
            label: Some("path surface"),
            size: Extent3d {
                width: image.width(),
                height: image.height(),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: TextureFormat::Rgba8UnormSrgb,
            usage: TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
        },
        util::TextureDataOrder::LayerMajor,
        image.as_raw(),
    );
    let view = texture.create_view(&Default::default());
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipe.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(&view),
            },
        ],
    })
}

impl Render {
    pub fn material(&mut self, img: &RgbaImage) {
        self.group = bindings(&self.device, &self.queue, &self.pipe, &self.uniform, img);
    }
    pub async fn new(window: Arc<Window>) -> Result<Self, String> {
        let size = window.inner_size();
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN | Backends::DX12,
            ..Default::default()
        });
        let surface = instance.create_surface(window).map_err(|e| e.to_string())?;
        let adapter = instance
            .request_adapter(&RequestAdapterOptions {
                power_preference: PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
            })
            .await
            .ok_or("Vulkan / DX12 unavailable")?;
        let info = adapter.get_info();
        let backend = format!("{:?} {}", info.backend, info.name);
        let (device, queue) = adapter
            .request_device(&DeviceDescriptor::default(), None)
            .await
            .map_err(|e| e.to_string())?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("surface format")?;
        config.present_mode = PresentMode::AutoVsync;
        config.desired_maximum_frame_latency = 2;
        surface.configure(&device, &config);
        let depth = depth(&device, &config);
        let shader = device.create_shader_module(include_wgsl!("scene.wgsl"));
        let uniform = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 80,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipe = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Terraces"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Uint32,3=>Float32x3],
                }],
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(config.format.into())],
            }),
            primitive: PrimitiveState {
                cull_mode: Some(Face::Back),
                ..Default::default()
            },
            depth_stencil: Some(DepthStencilState {
                format: TextureFormat::Depth32Float,
                depth_write_enabled: true,
                depth_compare: CompareFunction::Less,
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let group = bindings(
            &device,
            &queue,
            &pipe,
            &uniform,
            &RgbaImage::from_pixel(1, 1, image::Rgba([250, 215, 166, 255])),
        );
        Ok(Self {
            surface,
            config,
            device,
            queue,
            pipe,
            depth,
            uniform,
            group,
            meshes: Vec::new(),
            visible: Vec::new(),
            backend,
        })
    }
    pub fn upload(&mut self, sections: &[Vec<Vertex>]) {
        self.visible = vec![true; sections.len()];
        self.meshes = sections
            .iter()
            .map(|vertices| {
                let buffer = self.device.create_buffer_init(&util::BufferInitDescriptor {
                    label: Some("visible faces"),
                    contents: bytemuck::cast_slice(vertices.as_slice()),
                    usage: BufferUsages::VERTEX,
                });
                (buffer, vertices.len() as u32)
            })
            .collect();
    }
    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth = depth(&self.device, &self.config);
    }
    pub fn draw(&mut self, eye: Vec3, dir: Vec3) -> Result<bool, String> {
        let frame = match self.surface.get_current_texture() {
            Ok(frame) => frame,
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                self.resize(self.config.width, self.config.height);
                return Ok(false);
            }
            Err(SurfaceError::Timeout) => return Ok(false),
            Err(e) => return Err(e.to_string()),
        };
        let aspect = self.config.width as f32 / self.config.height as f32;
        let vp =
            Mat4::perspective_rh(1.13, aspect, 0.04, 120.) * Mat4::look_to_rh(eye, dir, Vec3::Y);
        for (i, visible) in self.visible.iter_mut().enumerate() {
            let origin = Vec3::new((i % 3) as f32 * 16., 0., (i / 3) as f32 * 16.);
            *visible = intersects(vp, origin);
        }
        self.queue
            .write_buffer(&self.uniform, 0, bytemuck::cast_slice(&vp.to_cols_array()));
        self.queue.write_buffer(
            &self.uniform,
            64,
            bytemuck::cast_slice(&eye.extend(1.).to_array()),
        );
        let view = frame.texture.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, &view);
        self.queue.submit([encoder.finish()]);
        frame.present();
        Ok(self.visible.iter().any(|v| *v))
    }

    fn encode(&self, encoder: &mut CommandEncoder, view: &TextureView) {
        {
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color {
                            r: 0.39,
                            g: 0.75,
                            b: 0.94,
                            a: 1.,
                        }),
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
                    view: &self.depth,
                    depth_ops: Some(Operations {
                        load: LoadOp::Clear(1.),
                        store: StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
            });
            for ((mesh, len), visible) in self.meshes.iter().zip(&self.visible) {
                if !visible {
                    continue;
                }
                pass.set_pipeline(&self.pipe);
                pass.set_bind_group(0, &self.group, &[]);
                pass.set_vertex_buffer(0, mesh.slice(..));
                pass.draw(0..*len, 0..1);
            }
        }
    }
    /// Read an offscreen render only in the integration test. Normal frames never wait for readback.
    pub fn verify_picture(&self, save: bool) -> Result<(), String> {
        let w = self.config.width;
        let h = self.config.height;
        let stride = (w * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let extent = Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&TextureDescriptor {
            label: Some("scene verification"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format: self.config.format,
            usage: TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let buffer = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(stride) * u64::from(h),
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.encode(&mut encoder, &texture.create_view(&Default::default()));
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &buffer,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            extent,
        );
        self.queue.submit([encoder.finish()]);
        let slice = buffer.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        let _ = self.device.poll(Maintain::Wait);
        rx.recv()
            .map_err(|e| e.to_string())?
            .map_err(|e| e.to_string())?;
        let data = slice.get_mapped_range();
        let mut rgba = Vec::new();
        for row in data.chunks_exact(stride as usize) {
            rgba.extend_from_slice(&row[..w as usize * 4]);
        }
        let different = rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|pixel| pixel[..3] != rgba[..3])
            .count();
        if different < rgba.len() / 80 {
            return Err("no visible geometry in test frame".into());
        }
        if save {
            if matches!(
                self.config.format,
                TextureFormat::Bgra8UnormSrgb | TextureFormat::Bgra8Unorm
            ) {
                for pixel in rgba.as_chunks_mut::<4>().0 {
                    pixel.swap(0, 2)
                }
            }
            image::save_buffer("terraces.png", &rgba, w, h, image::ColorType::Rgba8)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
