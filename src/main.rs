use std::time::Duration;
use std::sync::Arc;
use sdl3::pixels::Color;
use sdl3::event::Event;
use sdl3::keyboard::Keycode;

use vulkano::VulkanLibrary;
use vulkano::instance::{Instance, InstanceCreateFlags, InstanceCreateInfo};
use vulkano::device::physical::PhysicalDeviceType;
use vulkano::device::{QueueFlags, Device, DeviceCreateInfo, QueueCreateInfo};
use vulkano::memory::allocator::StandardMemoryAllocator;
use vulkano::command_buffer::allocator::{
	StandardCommandBufferAllocator,
	StandardCommandBufferAllocatorCreateInfo
};
use vulkano::buffer::{Buffer, BufferCreateInfo, BufferUsage};
use vulkano::memory::allocator::{AllocationCreateInfo, MemoryTypeFilter};
use vulkano::command_buffer::{
	AutoCommandBufferBuilder, CommandBufferUsage, CopyImageToBufferInfo,
	RenderPassBeginInfo, SubpassBeginInfo, SubpassContents, SubpassEndInfo
};
use vulkano::sync::{self, GpuFuture};
use vulkano::pipeline::compute::ComputePipelineCreateInfo;
use vulkano::pipeline::layout::PipelineDescriptorSetLayoutCreateInfo;
use vulkano::pipeline::{
	Pipeline, ComputePipeline, PipelineLayout,
	PipelineShaderStageCreateInfo, PipelineBindPoint
};
use vulkano::descriptor_set::{DescriptorSet, WriteDescriptorSet};
use vulkano::descriptor_set::allocator::StandardDescriptorSetAllocator;
use vulkano::image::{Image, ImageCreateInfo, ImageType, ImageUsage};
use vulkano::format::Format;
use vulkano::format::ClearColorValue;
use vulkano::image::view::ImageView;
use vulkano::buffer::BufferContents;
use vulkano::pipeline::graphics::vertex_input::Vertex;
use std::convert::{TryFrom, TryInto};

use image::{ImageBuffer, Rgba};

mod vs {
	vulkano_shaders::shader!{
		ty: "vertex",
		src: r"
			#version 460

			layout(location = 0) in vec2 position;

			void main() {
    			gl_Position = vec4(pos, 0.0, 1.0);	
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
    			color = vec4(1.0, 0.0, 0.0, 1.0);	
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

pub fn main() {
	let sdl_context = sdl3::init().unwrap();
	let sdl_vid = sdl_context.video().unwrap();
	
	let window = sdl_vid.window("scop", 1280, 720).build().unwrap();
	let mut canvas = window.into_canvas();

	let library = VulkanLibrary::new().expect("No Vulkan Library");
	let instance = Instance::new(
		library,
		InstanceCreateInfo {
			flags: InstanceCreateFlags::ENUMERATE_PORTABILITY,
			..Default::default()
		},
	).expect("Failed To Create Instance");
	let mut physical_devices = instance
		.enumerate_physical_devices()
    	.expect("could not enumerate devices");
	let physical_device = physical_devices.find(
		|dev| dev.properties().device_type == PhysicalDeviceType::DiscreteGpu)
		.expect("no devices available");
	println!("Selected GPU:\n - {}", physical_device.properties().device_name);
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
				..Default::default()
			}
		)
		.expect("failed to create device");
	let queue = queues.next().unwrap();
	let memory_allocator = Arc::new(
			StandardMemoryAllocator::new_default(device.clone())
		);
	let sq3_4 = f32::sqrt(3.0) / 4.0;
	let vertexs = [
		vtx {position : [-sq3_2, 0.25]},
		vtx {position : [sq3_2, 0.25]},
		vtx {position : [0.0, 0.5]}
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
			vertex_buffer,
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
		.unwarp();
	let shader = cs::load(device.clone())
		.expect("failed to create shader module");
	let cs = shader.entry_point("main").unwrap();
	let stage = PipelineShaderStageCreateInfo::new(cs);
	let layout = PipelineLayout::new(
			device.clone(),
			PipelineDescriptorSetLayoutCreateInfo::from_stages([&stage])
				.into_pipeline_layout_create_info(device.clone())
				.unwrap()
		).unwrap();
	let compute_pipeline = ComputePipeline::new(
			device.clone(),
			None,
			ComputePipelineCreateInfo::stage_layout(stage, layout),
		).expect("failed to create compute pipeline");
	let descriptor_set_allocator = Arc::new(StandardDescriptorSetAllocator::new(
		device.clone(), Default::default()));
	let pipeline_layout = compute_pipeline.layout();
	let descriptor_set_layouts = pipeline_layout.set_layouts();
	let descriptor_set_layout_index = 0;
	let descriptor_set_layout = descriptor_set_layouts
		.get(descriptor_set_layout_index).unwrap();
	let image = Image::new(
			memory_allocator.clone(),
			ImageCreateInfo {
				image_type: ImageType::Dim2d,
				format: Format::R8G8B8A8_UNORM,
				extent: [1024, 1024, 1],
				usage: ImageUsage::STORAGE | ImageUsage::TRANSFER_SRC,
				..Default::default()
			},
			AllocationCreateInfo {
        		memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
        		..Default::default()
    		}
		)
		.unwrap();
	let view = ImageView::new_default(image.clone()).unwrap();
	let descriptor_set = DescriptorSet::new(
			descriptor_set_allocator,
			descriptor_set_layout.clone(),
			[WriteDescriptorSet::image_view(0, view.clone())],
			[]
		).unwrap();	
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
	let command_buffer_allocator = Arc::new(StandardCommandBufferAllocator::new(
		device.clone(),
		StandardCommandBufferAllocatorCreateInfo::default(),
	));
	let mut builder = AutoCommandBufferBuilder::primary(
			command_buffer_allocator,
			queue_family_index,
			CommandBufferUsage::OneTimeSubmit,
		)
		.unwrap();
	builder.unwrap();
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
	let image = ImageBuffer::<Rgba<u8>, _>::from_raw(
			1024, 1024, &buffer_content[..]
		).unwrap();
	image.save("buffer.png").unwrap();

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
