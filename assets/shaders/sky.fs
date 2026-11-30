#version 330
#include "common.glsl"
in vec3 fragPos;
in vec2 fragUV;
in vec2 fragUV2;
in vec3 fragNormal;
in vec4 fragTangent;
uniform sampler2D texture0;
uniform vec3 viewPos;
uniform float time;
uniform float flash;
uniform float exposure;
uniform float scanOn;
out vec4 finalColor;
void main() {
    vec3 d = normalize(fragPos - viewPos);
    vec2 uv = equirect(d);
    uv.x += time * 0.004;                     // облака ползут
    vec3 c = toLinear(texture(texture0, uv).rgb) * 0.55;
    float cl = texture(texture0, uv * vec2(2.0, 1.0) + vec2(time * 0.007, 0.0)).r;
    c *= 0.8 + cl * 0.5;
    c += vec3(0.55, 0.62, 0.85) * flash * (0.4 + cl * 1.5) * smoothstep(-0.05, 0.3, d.y);
    if (scanOn > 0.0) c = mix(c, vec3(dot(c, vec3(0.33))) * vec3(0.5, 0.7, 0.8), scanOn);
    finalColor = vec4(pow(tonemap(c * exposure), vec3(1.0 / 2.2)), 1.0);
}
