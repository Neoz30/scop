use std::fs::File;
use std::io::Read;
use matrix::vector::Vector;

pub type Vector2 = Vector<f32, 2>;
pub type Vector3 = Vector<f32, 3>;

pub struct OBJModel {
	pub positions: Vec<Vector3>,
	pub normals: Vec<Vector3>,
	pub textures: Vec<Vector2>,
	pub triangles: Vec<[u32; 3]>
}

impl OBJModel {
	pub fn load(path: &str) -> Result<OBJModel, &'static str> {
		let result = File::open(path);
		if !result.is_ok() {
			return Err("file couldn't be open");
		}	
		let mut file = result.unwrap();
		let mut contents = String::new();
		let result = file.read_to_string(&mut contents);
		if !result.is_ok() {
			return Err("file couldn't be read to the end");
		}
		result.unwrap();
		let lines = contents.lines().map(
			|l| l.split_whitespace().collect::<Vec<_>>()
		)
		.collect::<Vec<_>>();
		Ok(OBJModel {
			positions: lines.clone().into_iter()
				.filter(|l| l[0] == "v")
				.map(|l| Vector3::from([
					l[1].parse().unwrap_or(0.0),
					l[2].parse().unwrap_or(0.0),
					l[3].parse().unwrap_or(0.0)
				]))
				.collect::<Vec<_>>(),
			normals: lines.clone().into_iter()
				.filter(|l| l[0] == "vn")
				.map(|l| Vector3::from([
					l[1].parse().unwrap_or(0.0),
					l[2].parse().unwrap_or(0.0),
					l[3].parse().unwrap_or(0.0)
				]))
				.collect::<Vec<_>>(),
			textures: lines.clone().into_iter()
				.filter(|l| l[0] == "vt")
				.map(|l| Vector2::from([
					l[1].parse().unwrap_or(0.0),
					l[2].parse().unwrap_or(0.0)
				]))
				.collect::<Vec<_>>(),
			triangles: Vec::new()
		})
	}
}
