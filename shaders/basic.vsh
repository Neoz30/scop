#version 460 core

uniform float time;
uniform float scroll;
uniform mat4 projection;

layout (location = 0) in vec3 pos;
layout (location = 1) in vec3 vcol;
layout (location = 2) in vec2 uv;

out vec3 col;
out vec2 texcoord;

void main() {
	gl_Position = vec4(pos.xyz, 1.0);
	
	const float scl = 0.55;
	gl_Position.xyz = scl * gl_Position.xyz;
	
	float cosa = cos(time);
	float sina = sin(time);
	mat2 rot = mat2(cosa, sina, -sina, cosa);	
	gl_Position.xy = rot * gl_Position.xy;
	gl_Position.yz = rot * gl_Position.yz;

	gl_Position.xyz += vec3(0, 0, -2.5);

	gl_Position = projection * gl_Position;

	col = pow(vcol, vec3(2.2));
	texcoord = uv;
}
