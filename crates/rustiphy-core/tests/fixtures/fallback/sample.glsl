#version 450
#define PI 3.14159
#include "common/noise.glsl"

layout(location = 0) in vec3 position;
uniform mat4 modelView;

struct Light {
    vec3 color;
};

/* float hidden(float x) { return x; } */
float falloff(float d) {
    return 1.0 / (d * d);
}

void main() {
    float f = falloff(length(position));
    gl_Position = modelView * vec4(position * f, 1.0);
}
