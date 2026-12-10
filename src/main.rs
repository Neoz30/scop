use std::time::Duration;
use std::sync::Arc;
use sdl3::pixels::Color;
use sdl3::event::Event;
use sdl3::keyboard::Keycode;

use vulkano::VulkanLibrary;
use vulkano::buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage};
use vulkano::command_buffer::{
	AutoCommandBufferBuilder, CommandBufferUsage, CopyImageToBufferInfo,
	RenderPassBeginInfo, SubpassBeginInfo, SubpassContents,
	allocator::StandardCommandBufferAllocator
};
use vulkano::device::{
	Device, DeviceCreateInfo, QueueCreateInfo, QueueFlags,
	physical::PhysicalDeviceType, DeviceExtensions
};
use vulkano::format::Format;
use vulkano::image::view::ImageView;
use vulkano::image::{Image, ImageCreateInfo, ImageType, ImageUsage};
use vulkano::instance::{
	Instance, InstanceCreateFlags, InstanceCreateInfo, InstanceExtensions
};
use vulkano::memory::allocator::{
	AllocationCreateInfo, MemoryTypeFilter, StandardMemoryAllocator
};
use vulkano::pipeline::graphics::{
	color_blend::{ColorBlendAttachmentState, ColorBlendState},
	input_assembly::InputAssemblyState,
	multisample::MultisampleState,
    rasterization::RasterizationState,
	vertex_input::{Vertex, VertexDefinition},
	viewport::{Viewport, ViewportState},
	GraphicsPipelineCreateInfo
};
use vulkano::pipeline::layout::PipelineDescriptorSetLayoutCreateInfo;
use vulkano::pipeline::{
	GraphicsPipeline, PipelineLayout, PipelineShaderStageCreateInfo
};
use vulkano::render_pass::{Framebuffer, FramebufferCreateInfo, Subpass};
use vulkano::swapchain::{Surface, SurfaceApi};
use vulkano::sync::{self, GpuFuture};

use std::convert::{TryFrom, TryInto};
use std::iter::FromIterator;

mod vs {
	vulkano_shaders::shader!{
		ty: "vertex",
		src: r"
			#version 460

			layout(location = 0) in vec2 position;

			void main() {
    			gl_Position = vec4(position, 0.0, 1.0);	
			}
		"
	}
}

mod fs {
	vulkano_shaders::shader!{
		ty: "fragment",
		src: r"
			#version 460

			layout(location = 0) out vec4 color;

			void main() {
    			color = vec4(0.75, 0.75, 0.75, 1.0);	
			}
		"
	}
}

#[derive(BufferContents, Vertex)]
#[repr(C)]
struct vtx {
	#[format(R32G32_SFLOAT)]
	position: [f32; 2]
}

use vulkano::VulkanObject;

pub fn main() {
	let sdl_context = sdl3::init().unwrap();
	let sdl_vid = sdl_context.video().unwrap();
	
	let window = sdl_vid.window("scop", 1280, 720).vulkan().build().unwrap();
	let enabled_extensions = Surface::required_extensions(&window)
		.expect("failed to get SDL3 Vulkan extensions");

	let library = VulkanLibrary::new().expect("no vulkan library");
	let instance = Instance::new(
		library,
		InstanceCreateInfo {
			flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
			enabled_extensions: enabled_extensions,
			..Default::default()
		},
	).expect("failed to create instance");
	let surface = unsafe {
		Surface::from_window_ref(instance.clone(), &window)
			.unwrap()
	};
	println!("{:?}", enabled_extensions);	
	let mut canvas = window.into_canvas();
	let device_extensions = DeviceExtensions {
		khr_swapchain: true,
		..DeviceExtensions::empty()
	};
	let mut physical_devices = instance
		.enumerate_physical_devices()
    	.expect("could not enumerate devices");
	let physical_device_2 = physical_devices
		.filter(|p| p.supported_extensions().contains(&device_extensions))
		.filter_map(|p| {
			p.queue_family_properties()
				.iter()
				.enumerate()
				.position(|(i, q)| {
					q.queue_flags.contains(QueueFlags::GRAPHICS)
				})
				.map(|q| (p, q as u32))
		})
		.min_by_key(|(p, _)| match p.properties().device_type {
			PhysicalDeviceType::DiscreteGpu => 0,
			PhysicalDeviceType::IntegratedGpu => 1,
			PhysicalDeviceType::VirtualGpu => 2,
			PhysicalDeviceType::Cpu => 3,
			_ => 4
		})
		.expect("no devices available");
	for dev in instance.enumerate_physical_devices().expect(":)") {
		println!("\n{}", dev.properties().device_name);
		for (i, q) in dev.queue_family_properties().iter().enumerate() {
			println!("{:?}", q.queue_flags);
			println!("{:?}", dev.surface_support(i as u32, &surface));
		}
	}
	let physical_device = physical_device_2.0;
	println!("Selected GPU:\n - {}", physical_device.properties().device_name);
	let caps = physical_device.surface_capabilities(
			&surface, Default::default()
		).expect("failed to get surface capabilities");
	println!("{:?}", caps);
	let queue_family_index = physical_device.queue_family_properties().iter()
		.position(|family| family.queue_flags.contains(QueueFlags::GRAPHICS))
		.expect("no graphics queue family") as u32;
	let (device, mut queues) = Device::new(
			physical_device,
			DeviceCreateInfo {
				queue_create_infos: vec![QueueCreateInfo {
					queue_family_index,
					..Default::default()
				}],
				enabled_extensions: device_extensions,
				..Default::default()
			}
		)
		.expect("failed to create device");
	let queue = queues.next().unwrap();
	let memory_allocator = Arc::new(
			StandardMemoryAllocator::new_default(device.clone())
		);
	let image = Image::new(
			memory_allocator.clone(),
			ImageCreateInfo {
				image_type: ImageType::Dim2d,
				format: Format::R8G8B8A8_UNORM,
				extent: [1024, 1024, 1],
				usage: ImageUsage::COLOR_ATTACHMENT | ImageUsage::TRANSFER_SRC,
				..Default::default()
			},
			AllocationCreateInfo {
        		memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
        		..Default::default()
    		}
		)
		.unwrap();
	let buff = Buffer::from_iter(
			memory_allocator.clone(),
			BufferCreateInfo {
				usage: BufferUsage::TRANSFER_DST,
				..Default::default()
			},
			AllocationCreateInfo {
				memory_type_filter: MemoryTypeFilter::PREFER_HOST
					| MemoryTypeFilter::HOST_RANDOM_ACCESS,
					..Default::default()
			},
			(0..1024 * 1024 * 4).map(|_| 0u8)
		)
		.expect("failed to create buffer");
	let vertexs = [
		vtx {position : [-0.505, -0.505]},
		vtx {position : [0.495, -0.505]},
		vtx {position : [-0.505, 0.495]},
		vtx {position : [0.505, -0.495]},
		vtx {position : [-0.495, 0.505]},
		vtx {position : [0.505, 0.505]}
	];
	let vertex_buffer = Buffer::from_iter(
			memory_allocator.clone(),
			BufferCreateInfo {
				usage: BufferUsage::VERTEX_BUFFER,
				..Default::default()
			},
			AllocationCreateInfo {
				memory_type_filter: MemoryTypeFilter::PREFER_DEVICE
					| MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
				..Default::default()
			},
			vertexs,
		)
		.expect("failed to create buffer");
	let render_pass = vulkano::single_pass_renderpass!(
			device.clone(),
			attachments: {
				color: {
					format: Format::R8G8B8A8_UNORM,
					samples: 1,
					load_op: Clear,
					store_op: Store
				}
			},
			pass: {
				color: [color],
				depth_stencil: {}
			}
		)
		.unwrap();
	let viewport = Viewport {
			offset: [0.0, 0.0],
			extent: [1024.0, 1024.0],
			depth_range: 0.0..=1.0
		};
	let view = ImageView::new_default(image.clone()).unwrap();
	let framebuffer = Framebuffer::new(
			render_pass.clone(),
			FramebufferCreateInfo {
				attachments: vec![view.clone()],
				..Default::default()
			}
		)
		.unwrap();
	let vs = vs::load(device.clone())
		.expect("failed to create vertex shader module");
	let fs = fs::load(device.clone())
		.expect("failed to create fragment shader module");
	let pipeline = {
		let vs = vs.entry_point("main").unwrap();
		let fs = fs.entry_point("main").unwrap();
		let vertex_input_state = vtx::per_vertex()
			.definition(&vs)
			.unwrap();
		let stages = [
			PipelineShaderStageCreateInfo::new(vs),
			PipelineShaderStageCreateInfo::new(fs)
		];
		let layout = PipelineLayout::new(
				device.clone(),
				PipelineDescriptorSetLayoutCreateInfo::from_stages(&stages)
					.into_pipeline_layout_create_info(device.clone())
					.unwrap()
			)
			.unwrap();
		let subpass = Subpass::from(render_pass.clone(), 0).unwrap();
		GraphicsPipeline::new(
			device.clone(),
			None,
			GraphicsPipelineCreateInfo {
				stages: stages.iter().cloned().collect(),
				vertex_input_state: Some(vertex_input_state),
				input_assembly_state: Some(InputAssemblyState::default()),
				viewport_state: Some(ViewportState {
					viewports: vec![viewport].into(),
					..Default::default()
				}),
				rasterization_state: Some(RasterizationState::default()),
				multisample_state: Some(MultisampleState::default()),
				color_blend_state: Some(ColorBlendState::with_attachment_states(
					subpass.num_color_attachments(),
					ColorBlendAttachmentState::default(),
				)),
				subpass: Some(subpass.into()),
				..GraphicsPipelineCreateInfo::layout(layout)
			}
		)
		.unwrap()
	};
	let command_buffer_allocator = Arc::new(
		StandardCommandBufferAllocator::new(device.clone(), Default::default(),)
	);
	let mut builder = AutoCommandBufferBuilder::primary(
			command_buffer_allocator.clone(),
			queue_family_index,
			CommandBufferUsage::OneTimeSubmit,
		)
		.unwrap();
	builder.begin_render_pass(
			RenderPassBeginInfo {
				clear_values: vec![Some([0.05, 0.05, 0.05, 1.].into())],
				..RenderPassBeginInfo::framebuffer(framebuffer.clone())
			},
			SubpassBeginInfo {
				contents: SubpassContents::Inline,
				..Default::default()
			}
		)
		.unwrap()
		.bind_pipeline_graphics(pipeline.clone())
		.unwrap()
		.bind_vertex_buffers(0, vertex_buffer.clone())
		.unwrap();
	unsafe {
		builder.draw(3, 1, 0, 0).unwrap();
		builder.draw(3, 1, 3, 0).unwrap();
	}
	builder.end_render_pass(Default::default()).unwrap();
	builder.copy_image_to_buffer(CopyImageToBufferInfo::image_buffer(
			image.clone(),
			buff.clone()
		))
		.unwrap();
	let command_buffer = builder.build().unwrap();
	let future = sync::now(device.clone())
		.then_execute(queue.clone(), command_buffer)
		.unwrap()
		.then_signal_fence_and_flush()
		.unwrap();
	future.wait(None).unwrap();
	let buffer_content = buff.read().unwrap();	

	canvas.set_draw_color(Color::RGB(0, 255, 255));
	canvas.clear();
	canvas.present();

	let mut event_pump = sdl_context.event_pump().unwrap();
	let mut i = 0;
	let mut running = true;
	while running {
		i = (i + 1) % 65535;
		let t = ((f64::sin(i as f64 / 60.0) * 0.5 + 0.5) * 255.0) as u8;
		canvas.set_draw_color(Color::RGB(t, 64, 255 - t));
		canvas.clear();
		canvas.present();

		for event in event_pump.poll_iter() {
            match event {
                Event::Quit {..} |
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                    running = false;
                },
                _ => {}
            }
        }

		::std::thread::sleep(Duration::new(0, 1_000_000_000u32 / 60));
	}
}
