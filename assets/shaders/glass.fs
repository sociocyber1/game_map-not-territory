#version 330
#include "common.glsl"
// Стекло окна: капли и стекающие дорожки, отражение комнаты, вспышки молний.
in vec3 fragPos;
in vec2 fragUV;
in vec2 fragUV2;
in vec3 fragNormal;
in vec4 fragTangent;
uniform sampler2D texture0;  // карта капель (rg — нормаль капли, b — маска)
uniform sampler2D envMap;
uniform vec3 viewPos;
uniform float time;
uniform float flash;
uniform float exposure;
uniform vec2 glassSize;      // метры — чтобы капли были одного размера на любом окне
uniform float scanOn;
out vec4 finalColor;

vec3 drops(vec2 uv) {
    vec3 a = texture(texture0, uv).rgb;
    // стекающие дорожки: второй слой, сдвиг вниз со временем
    vec2 uv2 = uv * vec2(0.6, 0.35) + vec2(0.0, time * 0.18);
    vec3 b = texture(texture0, uv2 + vec2(0.37, 0.11)).rgb;
    b.b *= smoothstep(0.3, 0.8, fract(uv.x * 7.0 + 0.3)) * 0.0 + 1.0;
    // мелкие капли: только «пятнышки» маски выше порога, чтобы стекло было прозрачным
    vec3 c = texture(texture0, uv * 1.9 + vec2(0.0, time * 0.05)).rgb;
    a.b = smoothstep(0.35, 0.9, a.b);
    b.b = smoothstep(0.45, 0.95, b.b);
    c.b = smoothstep(0.5, 0.95, c.b);
    float m = max(a.b, max(b.b * 0.8, c.b * 0.5));
    vec2 n = (a.rg - 0.5) * a.b + (b.rg - 0.5) * b.b + (c.rg - 0.5) * c.b * 0.5;
    return vec3(n, m);
}

void main() {
    vec2 uv = fragUV * glassSize * 2.6;
    vec3 d = drops(uv);
    vec3 N = normalize(fragNormal + vec3(d.x, d.y, 0.0) * 1.5);
    vec3 V = normalize(viewPos - fragPos);
    vec3 R = reflect(-V, N);
    vec3 env = toLinear(texture(envMap, equirect(R)).rgb);
    float F = 0.04 + 0.96 * pow(1.0 - max(dot(N, V), 0.0), 5.0);
    vec3 col = env * (0.2 + F) * 0.5;
    // капли преломляют свет улицы: светлые блики по краю капли
    float rim = clamp(length(d.xy) * 4.0, 0.0, 1.0);
    col += vec3(0.6, 0.66, 0.78) * d.z * (0.05 + rim * 0.25);
    col += vec3(0.8, 0.88, 1.0) * flash * (0.15 + d.z * 0.6);
    float a = 0.05 + F * 0.3 + d.z * (0.12 + rim * 0.25) + flash * 0.06;
    if (scanOn > 0.0) col *= 0.6;
    finalColor = vec4(pow(tonemap(col * exposure), vec3(1.0 / 2.2)), clamp(a, 0.0, 0.85));
}
