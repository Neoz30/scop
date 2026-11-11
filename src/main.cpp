#include <glad.h>
#include <SDL2/SDL.h>
#include <iostream>
#include <fstream>
#include <ctime>
#include "loaderOBJ.hpp"

static size_t width = 1280;
static size_t height = 720;

class Shader {
	uint32_t id;
	bool created;
public:
	Shader(std::string path, GLenum type) {
		created = true;
		id = glCreateShader(type);
	
		std::ifstream file(path);
		if (!file.is_open()) {
			std::cout << "Shader file don't exist !\n";
			created = false;
			return ;
		}
		std::string line;
		std::string content;
		while (std::getline(file, line))
			content += line + "\n";
		const char* source = content.c_str();
	
		glShaderSource(id, 1, &source, NULL);
		glCompileShader(id);
		int success;
		glGetShaderiv(id, GL_COMPILE_STATUS, &success);
		if (success)
			return ;
		created = false;
		int len = 0;
		glGetShaderiv(id, GL_INFO_LOG_LENGTH, &len);
		char *infoLog = new char[len];
		glGetShaderInfoLog(id, len, NULL, infoLog);
		std::cout << "Shader compilation error :\n" << infoLog << std::endl;
		delete[] infoLog;
	}

	~Shader() {
		glDeleteShader(id);
	}

	uint32_t getID() const {
		return (id);	
	}

	bool isCreated() const {
		return (created);
	}
};

class ShaderProgram {
	uint32_t id;
	bool created;
public:
	ShaderProgram(const Shader& vertexShader, const Shader& fragmentShader) {
		created = true;
		id = glCreateProgram();
		glAttachShader(id, vertexShader.getID());
		glAttachShader(id, fragmentShader.getID());
		glLinkProgram(id);
	
		int success;
		glGetProgramiv(id, GL_LINK_STATUS, &success);
		if (success)
			return ;
	
		created = false;
		int len = 0;
		glGetProgramiv(id, GL_INFO_LOG_LENGTH, &len);
		char *infoLog = new char[len];
		glGetProgramInfoLog(id, len, NULL, infoLog);
		std::cout << "Shader program linking error:\n" << infoLog << std::endl;
		delete[] infoLog;
	}

	~ShaderProgram() {
		glDeleteProgram(id);
	}

	uint32_t getID() const {
		return (id);
	};

	bool isCreated() const {
		return (created);
	}
};

vector<float> interlaceAttribute(ModelOBJ& model) {
	vector<float> vertex;
	const vector<float>& geometry = model.getGeometry();
	const vector<float>& texture = model.getTexture();

	std::map<size_t, size_t> tmp;
	for (const auto& item : model.getMapID()) {
		tmp[item.second] = item.first;
	}

	for (const auto& item : tmp) {
		size_t id = item.second;
		size_t i = (id >> 32) * 3;
		vertex.push_back(geometry[i + 0]);
		vertex.push_back(geometry[i + 1]);
		vertex.push_back(geometry[i + 2]);
		float x = (rand() & 255) / 255.f;
		float y = (rand() & 255) / 255.f;
		float z = (rand() & 255) / 255.f;
		float inv = 1.f / sqrt(x * x + y * y + z * z);
		vertex.push_back(x * inv);
		vertex.push_back(y * inv);
		vertex.push_back(z * inv);
		i = (id & 0xffffffff) * 2;
		vertex.push_back(texture[i + 0]);
		vertex.push_back(texture[i + 1]);
	}	
	return (vertex);
}

void projectionMatrix(float* mat, float fov, float near, float far) {
	for (size_t i = 0; i < 16; ++i)
		mat[i] = 0.0;

	fov = fov / 180.0 * M_PI;
	float focal = 1.0 / std::tan(fov * 0.5);
	float aspectRatio = (float)width / height;
	mat[0] = focal;
	mat[5] = focal;
	if (width >= height)
		mat[0] /= aspectRatio;
	else
		mat[5] *= aspectRatio;
	mat[10] = -(near + far) / (far - near);
	mat[11] = -1;
	mat[14] = -(2 * far * near) / (far - near);
}

float easeOutElastic(float t) {
	const float c4 = (2 * M_PI) / 3;
	if (t < 0.0)
		t = 0.0;
	if (t > 1.0)
		t = 1.0;
	return (std::pow(2.0, -10.0 * t) * std::sin((t * 10.0 - 0.75) * c4) + 1);
}

#define STB_IMAGE_IMPLEMENTATION
#include "stb_image.h"

int main(int argc, char** argv)
{
	if (argc != 2) {
		cout << "No model provided as argument\n";
		return (1);
	}

	srand(time(NULL));
	ModelOBJ model(argv[1]);

	if (SDL_Init(SDL_INIT_VIDEO))
		return (1);
	
	SDL_GL_SetAttribute(SDL_GL_CONTEXT_MAJOR_VERSION, 4);
	SDL_GL_SetAttribute(SDL_GL_CONTEXT_MINOR_VERSION, 6);
	SDL_GL_SetAttribute(SDL_GL_CONTEXT_PROFILE_MASK,
		SDL_GL_CONTEXT_PROFILE_CORE);
	SDL_GL_SetAttribute(SDL_GL_DOUBLEBUFFER, 1);

	SDL_Window* window = SDL_CreateWindow("Scop",
		SDL_WINDOWPOS_CENTERED, SDL_WINDOWPOS_CENTERED, width, height,
		SDL_WINDOW_OPENGL | SDL_WINDOW_SHOWN | SDL_WINDOW_RESIZABLE);
	
	if (!window)
	{
		SDL_Quit();
		return (1);
	}

	SDL_GLContext glContext = SDL_GL_CreateContext(window);
    if (!glContext) {
        SDL_DestroyWindow(window);
        SDL_Quit();
        return (1);
    }

	if (!gladLoadGLLoader((GLADloadproc)SDL_GL_GetProcAddress)) {
		SDL_GL_DeleteContext(glContext);
		SDL_DestroyWindow(window);
		SDL_Quit();
		return (1);
	}

	bool running = true;

	Shader vertexShader("shaders/basic.vsh", GL_VERTEX_SHADER);
	if (!vertexShader.isCreated())
		return (1);
	
	Shader fragmentShader("shaders/basic.fsh", GL_FRAGMENT_SHADER);
	if (!fragmentShader.isCreated())
		return (1);

	ShaderProgram shaderProgram(vertexShader, fragmentShader);
	if (!shaderProgram.isCreated()) {
		return (1);
	}

	const float fillColor[3] = {0.01f, 0.01f, 0.01f};	
	
	vector<float> vertexs = interlaceAttribute(model);
	const float* vertices = vertexs.data();
	const size_t v_bytes = vertexs.size() * sizeof(float);
	const uint32_t* indices = model.getTriangle().data();
	const size_t i_bytes = model.getTriangle().size() * sizeof(uint32_t);

	uint32_t VAO;
	glGenVertexArrays(1, &VAO);
	glBindVertexArray(VAO);

	uint32_t VBO;
	glGenBuffers(1, &VBO);
	glBindBuffer(GL_ARRAY_BUFFER, VBO);
	glBufferData(GL_ARRAY_BUFFER, v_bytes, vertices, GL_STATIC_DRAW);

	uint32_t EBO;
	glGenBuffers(1, &EBO);
	glBindBuffer(GL_ELEMENT_ARRAY_BUFFER, EBO);
	glBufferData(GL_ELEMENT_ARRAY_BUFFER,
		i_bytes, indices, GL_STATIC_DRAW);

	glVertexAttribPointer(0, 3, GL_FLOAT, GL_FALSE, 8 * sizeof(float), NULL);	
	glEnableVertexAttribArray(0);
	glVertexAttribPointer(1, 3, GL_FLOAT, GL_FALSE, 8 * sizeof(float),
		(void*)(3 * sizeof(float)));
	glEnableVertexAttribArray(1);
	glVertexAttribPointer(2, 2, GL_FLOAT, GL_FALSE, 8 * sizeof(float),
		(void*)(6 * sizeof(float)));	
	glEnableVertexAttribArray(2);
	
	uint32_t texture;
	glGenTextures(1, &texture);
	glBindTexture(GL_TEXTURE_2D, texture);	
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_S, GL_REPEAT);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_WRAP_T, GL_REPEAT);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MIN_FILTER, GL_LINEAR);
	glTexParameteri(GL_TEXTURE_2D, GL_TEXTURE_MAG_FILTER, GL_LINEAR);
	// Wait need to have a image loader ...
	int w, h, channels;
	const uint8_t* img = stbi_load("textures/portal2_cube_heart.png",
		&w, &h, &channels, 0);
	glTexImage2D(GL_TEXTURE_2D, 0, GL_RGBA, w, h, 0,
		GL_RGBA, GL_UNSIGNED_BYTE, img);

	glEnable(GL_CULL_FACE);
	glCullFace(GL_BACK);

	glEnable(GL_DEPTH_TEST);
	glDepthFunc(GL_LESS);
	
	float projection[16];
	projectionMatrix(projection, 85, 0.1, 100);	
	
	float mouse_scroll = 7.0f;
	float mouse_scroll2 = 7.0f;
	float scroll_time = 0.0f;
	float time = 0.0f;
	while (running)
	{
		SDL_Event event;
		while (SDL_PollEvent(&event)) {
			if (event.type == SDL_QUIT)
				running = false;
			if (event.type == SDL_WINDOWEVENT
					&& event.window.event == SDL_WINDOWEVENT_SIZE_CHANGED) {
				width = event.window.data1;
				height = event.window.data2;

				glViewport(0, 0, width, height);
				projectionMatrix(projection, 85, 0.1, 100);
			}
			if (event.type == SDL_MOUSEWHEEL) {
				mouse_scroll2 = mouse_scroll;
				scroll_time = time;
				mouse_scroll += event.wheel.y;
			}
		}

		glClearColor(fillColor[0], fillColor[1], fillColor[2], 1.0f);
		glClear(GL_COLOR_BUFFER_BIT | GL_DEPTH_BUFFER_BIT);

		glUseProgram(shaderProgram.getID());
		glBindTexture(GL_TEXTURE_2D, texture);
		glBindVertexArray(VAO);
		glDrawElements(
			GL_TRIANGLES,
			i_bytes / sizeof(uint32_t),
			GL_UNSIGNED_INT,
			0
		);
		time = (float)SDL_GetTicks() / 1000;
		glUniform1f(glGetUniformLocation(shaderProgram.getID(), "time"),
			time
		);
		float scroll = mouse_scroll2 + (mouse_scroll - mouse_scroll2)
			* easeOutElastic((time - scroll_time) * 1.0);
		glUniform1f(glGetUniformLocation(shaderProgram.getID(), "scroll"),
			scroll
		);
		glUniformMatrix4fv(
			glGetUniformLocation(shaderProgram.getID(), "projection"),
			1,
			GL_FALSE,
			projection
		);
		glBindVertexArray(0);

		SDL_GL_SwapWindow(window);
	}

	glDeleteVertexArrays(1, &VAO);
	glDeleteBuffers(1, &VBO);

	SDL_GL_DeleteContext(glContext);
	SDL_DestroyWindow(window);
	SDL_Quit();
}
