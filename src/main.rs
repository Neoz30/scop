use std::sync::Arc;
use sdl3::event::Event;
use sdl3::keyboard::Keycode;

use vulkano::VulkanLibrary;
use vulkano::buffer::{Buffer, BufferContents, BufferCreateInfo, BufferUsage};
use vulkano::buffer::subbuffer::Subbuffer;
use vulkano::command_buffer::{
	AutoCommandBufferBuilder, CommandBufferUsage,
	RenderPassBeginInfo, SubpassBeginInfo, SubpassContents,
	allocator::StandardCommandBufferAllocator,
	auto::PrimaryAutoCommandBuffer
};
use vulkano::device::{
	Device, DeviceCreateInfo, QueueCreateInfo, QueueFlags, Queue,
	physical::{PhysicalDevice, PhysicalDeviceType}, DeviceExtensions
};
use vulkano::image::view::ImageView;
use vulkano::image::{Image, ImageUsage};
use vulkano::instance::{Instance, InstanceCreateFlags, InstanceCreateInfo};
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
use vulkano::render_pass::{
	Framebuffer, FramebufferCreateInfo, RenderPass, Subpass
};
use vulkano::shader::ShaderModule;
use vulkano::swapchain::{
	self, Surface, Swapchain, SwapchainCreateInfo, SwapchainPresentInfo};
use vulkano::sync::{self, GpuFuture, future::FenceSignalFuture};
use vulkano::{VulkanError, Validated};

use std::convert::{TryFrom, TryInto};

mod loader_obj;
use loader_obj::{OBJModel, Vector3, Vector2};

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

			layout(location = 0) out vec4 f_color;

			void main() {
    			f_color = vec4(0.75, 0.75, 0.75, 1.0);	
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

fn select_graphic_card(
	instance: &Arc<Instance>,
	surface: &Arc<Surface>,
	device_extensions: &DeviceExtensions
) -> (Arc<PhysicalDevice>, u32) {
	instance
		.enumerate_physical_devices()
		.expect("could not enumerate devices")
		.filter(|p| p.supported_extensions().contains(&device_extensions))
		.filter_map(|p| {
			p.queue_family_properties()
				.iter()
				.enumerate()
				.position(|(i, q)| {
					q.queue_flags.contains(QueueFlags::GRAPHICS)
						&& p.surface_support(i as u32, &surface).unwrap_or(false)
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
		.expect("no devices available")
}

fn get_render_pass(
	device: Arc<Device>,
	swapchain: &Arc<Swapchain>
) -> Arc<RenderPass> {
	vulkano::single_pass_renderpass!(
		device.clone(),
		attachments: {
			color: {
				format: swapchain.image_format(),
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
	.unwrap()
}

fn get_framebuffers(
	images: &[Arc<Image>],
	render_pass: &Arc<RenderPass>
) -> Vec<Arc<Framebuffer>> {
	images
		.iter()
		.map(|image| {
			let view = ImageView::new_default(image.clone()).unwrap();
			Framebuffer::new(
				render_pass.clone(),
				FramebufferCreateInfo {
					attachments: vec![view],
					..Default::default()
				}
			)
			.unwrap()
		})
		.collect::<Vec<_>>()
}

fn get_pipeline(
	device: Arc<Device>,
	vs: Arc<ShaderModule>,
	fs: Arc<ShaderModule>,
	render_pass: Arc<RenderPass>,
	viewport: Viewport
) -> Arc<GraphicsPipeline> {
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
}

fn get_command_buffers(
	command_buffer_allocator: Arc<StandardCommandBufferAllocator>,
	queue: &Arc<Queue>,
	pipeline: &Arc<GraphicsPipeline>,
	framebuffers: &Vec<Arc<Framebuffer>>,
	vertex_buffer: &Subbuffer<[vtx]>
) -> Vec<Arc<PrimaryAutoCommandBuffer>> {
	framebuffers
		.iter()
		.map(|framebuffer| {
			let mut builder = AutoCommandBufferBuilder::primary(
				command_buffer_allocator.clone(),
				queue.queue_family_index(),
				CommandBufferUsage::MultipleSubmit,
			)
			.unwrap();
			builder
				.begin_render_pass(
					RenderPassBeginInfo {
						clear_values: vec![Some([0.1, 0.1, 0.1, 1.0].into())],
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
				builder
					.draw(3, 1, 0, 0).unwrap()
					.draw(3, 1, 3, 0).unwrap();
			}
			builder.end_render_pass(Default::default()).unwrap();
			builder.build().unwrap()
		})
		.collect()
}

pub fn main() {
	let sdl_context = sdl3::init().unwrap();
	let sdl_vid = sdl_context.video().unwrap();

	let dimensions = (1280, 720);	
	let window = sdl_vid
		.window("scop", dimensions.0, dimensions.1)
		.vulkan().build().unwrap();
	let library = VulkanLibrary::new().expect("no vulkan library");
	let required_extensions = Surface::required_extensions(&window)
		.expect("failed to get SDL3 Vulkan extensions");
	let instance = Instance::new(
		library,
		InstanceCreateInfo {
			flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
			enabled_extensions: required_extensions,
			..Default::default()
		},
	).expect("failed to create instance");
	let surface = unsafe {
		Surface::from_window_ref(instance.clone(), &window)
			.unwrap()
	};
	let device_extensions = DeviceExtensions {
		khr_swapchain: true,
		..DeviceExtensions::empty()
	};	
	let (physical_device, queue_family_index) = select_graphic_card(
		&instance, &surface, &device_extensions);
	println!("Selected GPU:\n - {}", physical_device.properties().device_name);	
	let (device, mut queues) = Device::new(
			physical_device.clone(),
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
	let caps = physical_device
		.surface_capabilities(&surface, Default::default())
		.expect("failed to get surface capabilities");
	let composite_alpha = caps.supported_composite_alpha
		.into_iter().next().unwrap();
	let image_format = physical_device
		.surface_formats(&surface, Default::default())
		.unwrap()[0].0;
	let (mut swapchain, images) = Swapchain::new(
			device.clone(),
			surface.clone(),
			SwapchainCreateInfo {
				min_image_count: caps.min_image_count + 1,
				image_format,
				image_extent: dimensions.into(),
				image_usage: ImageUsage::COLOR_ATTACHMENT,
				composite_alpha,
				..Default::default()
			}
		)
		.unwrap();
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
	let render_pass = get_render_pass(device.clone(), &swapchain);
	let viewport = Viewport {
			offset: [0.0, 0.0],
			extent: [dimensions.0 as f32, dimensions.1 as f32],
			depth_range: 0.0..=1.0
		};
	let framebuffers = get_framebuffers(&images, &render_pass);
	let vs = vs::load(device.clone())
		.expect("failed to create vertex shader module");
	let fs = fs::load(device.clone())
		.expect("failed to create fragment shader module");
	let pipeline = get_pipeline(
		device.clone(),
		vs.clone(),
		fs.clone(),
		render_pass.clone(),
		viewport.clone()
	);
	let command_buffer_allocator = Arc::new(
		StandardCommandBufferAllocator::new(device.clone(), Default::default(),)
	);
	let command_buffers = get_command_buffers(
		command_buffer_allocator.clone(),
		&queue,
		&pipeline,
		&framebuffers,
		&vertex_buffer
	);

	let mut recreate_swapchain = false;
	let frames_in_flight = images.len();
	let mut fences: Vec<Option<Arc<FenceSignalFuture<_>>>> =
		vec![None; frames_in_flight];
	let mut previous_fence_i = 0;

	let _model = OBJModel::load("models/portal1_cube.obj").unwrap();

	let mut event_pump = sdl_context.event_pump().unwrap();
	'run: loop {
		for event in event_pump.poll_iter() {
            match event {
                Event::Quit {..} |
                Event::KeyDown { keycode: Some(Keycode::Escape), .. } => {
                    break 'run;
                },
                _ => {}
            }
        }
		if recreate_swapchain {
			recreate_swapchain = false;

			let new_dimensions = window.size();
			let (new_swapchain, _new_images) = swapchain
				.recreate(SwapchainCreateInfo {
					image_extent: new_dimensions.into(),
					..swapchain.create_info()
				})
				.expect("failed to recreate swapchain");
			swapchain = new_swapchain;

			//let new_framebuffers = get_framebuffers(
			//	&new_images, &render_pass.clone());
		}

		let (image_i, suboptimal, acquire_future) =
			match swapchain::acquire_next_image(swapchain.clone(), None)
				.map_err(Validated::unwrap)
			{
				Ok(r) => r,
				Err(VulkanError::OutOfDate) => {
					recreate_swapchain = true;
					continue 'run;
				},
				Err(e) => panic!("failed to acquire next image: {}", e)
			};
		recreate_swapchain |= suboptimal;

		if let Some(image_fence) = &fences[image_i as usize] {
			image_fence.wait(None).unwrap();
		}

		let previous_future = match fences[previous_fence_i as usize].clone() {
			None => {
				let mut now = sync::now(device.clone());
				now.cleanup_finished();
				now.boxed()
			}
			Some(fence) => fence.boxed()
		};

		let future = previous_future
			.join(acquire_future)
			.then_execute(
				queue.clone(),
				command_buffers[image_i as usize].clone()
			)
			.unwrap().
			then_swapchain_present(
				queue.clone(),
				SwapchainPresentInfo::swapchain_image_index(
					swapchain.clone(), image_i
				)
			)
			.then_signal_fence_and_flush();

		fences[image_i as usize] = match future.map_err(Validated::unwrap) {
			Ok(value) => Some(Arc::new(value)),
			Err(VulkanError::OutOfDate) => {
				recreate_swapchain = true;
				None
			},
			Err(e) => {
				println!("failed to flush future: {e}");
				None
			}
		};

		previous_fence_i = image_i;
	}
}
