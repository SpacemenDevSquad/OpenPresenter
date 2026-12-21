//! The shader programs, and what they are given.

use crate::gpu::device::Gpu;

/// Size of each uniform buffer: three `vec4<f32>` (the overlay's
/// rectangle, brightness and crop; the crossfade uses the first).
pub(crate) const PARAMS_SIZE: u64 = 48;

/// Render pipelines for one surface format.
pub(crate) struct Pipelines {
    pub(crate) format: wgpu::TextureFormat,
    pub(crate) crossfade: wgpu::RenderPipeline,
    pub(crate) overlay: wgpu::RenderPipeline,
    /// A slide's layers and its video, as they are (ADR-0011).
    pub(crate) layer: wgpu::RenderPipeline,
    /// Props, part of the way on (ADR-0014).
    pub(crate) prop: wgpu::RenderPipeline,
}

impl Gpu {
    /// Builds the pipelines for `format` unless they exist already.
    pub(crate) fn ensure_pipelines(&mut self, format: wgpu::TextureFormat) {
        if self
            .pipelines
            .iter()
            .any(|pipelines| pipelines.format == format)
        {
            return;
        }
        let make_pipeline = |label, layout: &wgpu::BindGroupLayout, entry: &str, blend| {
            let pipeline_layout =
                self.device
                    .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some(label),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
            self.device
                .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(&pipeline_layout),
                    vertex: wgpu::VertexState {
                        module: &self.shader,
                        entry_point: Some(&format!("{entry}_vertex")),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &self.shader,
                        entry_point: Some(&format!("{entry}_fragment")),
                        compilation_options: Default::default(),
                        targets: &[Some(wgpu::ColorTargetState {
                            format,
                            blend,
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: None,
                })
        };
        let crossfade = make_pipeline("crossfade", &self.crossfade_layout, "crossfade", None);
        let overlay = make_pipeline(
            "overlay",
            &self.overlay_layout,
            "overlay",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let layer = make_pipeline(
            "layer",
            &self.overlay_layout,
            "layer",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        let prop = make_pipeline(
            "prop",
            &self.overlay_layout,
            "prop",
            Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
        );
        self.pipelines.push(Pipelines {
            format,
            crossfade,
            overlay,
            layer,
            prop,
        });
    }

    pub(crate) fn pipelines(&self, format: wgpu::TextureFormat) -> &Pipelines {
        self.pipelines
            .iter()
            .find(|pipelines| pipelines.format == format)
            .expect("pipelines are built when each surface is configured")
    }

    /// A bind group drawing `view` with the overlay pipeline, placed by
    /// `params`.
    pub(crate) fn overlay_bind_group(
        &self,
        view: &wgpu::TextureView,
        params: &wgpu::Buffer,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("overlay"),
            layout: &self.overlay_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }

    pub(crate) fn crossfade_bind_group(
        &self,
        params: &wgpu::Buffer,
        from: &wgpu::TextureView,
        to: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("crossfade"),
            layout: &self.crossfade_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(from),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(to),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: params.as_entire_binding(),
                },
            ],
        })
    }
}
