#include "loaderOBJ.hpp"

static vector<string> split(string text, string sep) {
	size_t pos = 0;
	vector<string> part;
	while (pos < text.size()) {
		size_t finded = text.find(sep, pos);
		if (finded == string::npos)
			break ;
		part.push_back(text.substr(pos, finded - pos));
		pos = finded + sep.size();
	}
	part.push_back(text.substr(pos, text.size() - pos));
	return (part);
}

float node_dist(uint32_t a, uint32_t b, vector<float>& geometry) {
	float x = geometry[a * 3 + 0] - geometry[b * 3 + 0];
	float y = geometry[a * 3 + 1] - geometry[b * 3 + 1];
	float z = geometry[a * 3 + 2] - geometry[b * 3 + 2];

	return (sqrt(x * x + y * y + z * z));
}

ModelOBJ::ModelOBJ(string path) {
		ifstream file(path);

		if (!file.is_open())
			throw runtime_error("Model not found !");

		string line;
		while (getline(file, line)) {
			if (line[0] == 'o')
				break ;
		}
		size_t idx = 0;
		while (getline(file, line) && line[0] != 'o') {
			vector<string> args = split(line, " ");
			if (args[0] == "v") {
				if (args.size() < 4 || 5 < args.size())
					throw invalid_argument(
						"Geometry vertex not correctly formatted !\n");
				float w = 1.0;
				if (args.size() == 5)
					w = stof(args[4]);
				geometry.push_back(stof(args[1]) / w);
				geometry.push_back(stof(args[2]) / w);
				geometry.push_back(stof(args[3]) / w);
			}
			else if (args[0] == "vt") {
				if (args.size() != 3)
					throw range_error(
						"UV is not bidimensional !\n");
				texture.push_back(stof(args[1]));
				texture.push_back(stof(args[2]));
			}
			else if (args[0] == "f") {
				if (args.size() < 4)
					throw range_error(
						"Face is not 2D !\n");
				vector<size_t> nodes;
				vector<string> subargs;
				for (size_t i = 1; i < args.size(); i++) {
					subargs = split(args[i], "/");
					size_t geo = stoul(subargs[0]) - 1;
					size_t tex = stoul(subargs[1]) - 1;
					size_t id = (geo << 32) + tex;
					if (map_id.find(id) == map_id.end())
						map_id[id] = idx++;
					nodes.push_back(map_id[id]);
				}
				// Triangulate polygon like a fan (0, n, n + 1)
				for (size_t i = 1; i + 1 < nodes.size(); i++) {
					triangle.push_back(nodes[0]);
					triangle.push_back(nodes[i]);
					triangle.push_back(nodes[i + 1]);
				}
			}
		}
	}

ModelOBJ::~ModelOBJ() {}

const vector<float>& ModelOBJ::getGeometry() {
	return (geometry);
}

const vector<uint32_t>& ModelOBJ::getTriangle() {
	return (triangle);
}

const vector<float>& ModelOBJ::getTexture() {
	return (texture);
}

const map<size_t, size_t>& ModelOBJ::getMapID() {
	return (map_id);
}
