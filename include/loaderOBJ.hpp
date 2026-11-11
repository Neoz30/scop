#include <vector>
#include <map>
#include <fstream>
#include <iostream>
#include <string>
#include <stdexcept>
#include <cmath>

using namespace std;

class ModelOBJ {
	vector<float> geometry; // pack into 3
	vector<float> texture; // pack into 2
	vector<float> normal; // pack into 3
	vector<uint32_t> triangle; // pack into 3
	map<size_t, size_t> map_id;

public:
	ModelOBJ(string path);
	~ModelOBJ();

	const vector<float>& getGeometry();
	const vector<float>& getTexture();
	const vector<uint32_t>& getTriangle();
	const map<size_t, size_t>& getMapID();
};
