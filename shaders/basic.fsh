#version 460 core

uniform sampler2D tex;
uniform float scroll;

in vec3 col;
in vec2 texcoord;
out vec4 fragColor;

mat4 dither = 0.0625 * mat4(
	0, 12, 3, 15,
	8, 4, 11, 7,
	2, 14, 1, 13,
	10, 6, 9, 5
);

void main() {
	vec3 finalCol = texture2D(tex, texcoord).rgb;
	/*float luminosity = pow(dot(finalCol, vec3(0.2126, 0.7152, 0.0722)),
		 1.0 / 2.2);
	ivec2 pos = ivec2(mod(gl_FragCoord.xy, 4.0));
	finalCol = (dither[pos.x][pos.y] <= luminosity) ?
	vec3(0.607, 0.737, 0.058) : vec3(0.188, 0.384, 0.188);*/
	fragColor = vec4(mix(finalCol, col, clamp(scroll * 0.1, 0.0, 1.0)), 1.0f);
}
