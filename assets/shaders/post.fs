#version 330
// Постобработка в духе Max Payne 2: плёночное зерно, виньетка,
// мягкое свечение, тёплые света и холодные тени.
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform float time;
uniform float flash;
uniform float vignette;
uniform float grain;
uniform float scanOn;
uniform float bloomOn;
uniform float fade;           // 0 — чёрный экран, 1 — норма
uniform vec2 res;
out vec4 finalColor;

float hash(vec2 p) { return fract(sin(dot(p, vec2(12.9898, 78.233))) * 43758.5453); }

void main() {
    vec2 uv = fragTexCoord;
    vec3 c = texture(texture0, uv).rgb;
    if (bloomOn > 0.5) {
        vec3 b = textureLod(texture0, uv, 3.0).rgb * 0.45 + textureLod(texture0, uv, 5.0).rgb * 0.55;
        c += max(b - 0.42, 0.0) * 0.9;
    }
    // цветокоррекция: холодные тени, тёплые света
    float l = dot(c, vec3(0.299, 0.587, 0.114));
    vec3 shadowTint = vec3(0.92, 0.98, 1.08);
    vec3 lightTint = vec3(1.06, 1.0, 0.9);
    c *= mix(shadowTint, lightTint, smoothstep(0.1, 0.7, l));
    c = mix(vec3(l), c, 0.88);                         // чуть приглушить насыщенность
    c = (c - 0.5) * 1.06 + 0.5;                         // контраст
    c += flash * vec3(0.05, 0.06, 0.08);
    // режим Scan: голубой оттенок и линии развёртки
    if (scanOn > 0.0) {
        float sl = 0.97 + 0.03 * sin(uv.y * res.y * 1.5 + time * 30.0);
        c = mix(c, c * vec3(0.8, 1.0, 1.1) * sl, scanOn);
    }
    // виньетка
    vec2 q = uv - 0.5;
    float v = 1.0 - dot(q, q) * vignette * 2.2;
    c *= clamp(v, 0.0, 1.0);
    // зерно
    float g = hash(uv * res + fract(time * 7.13) * 100.0) - 0.5;
    c += g * grain * (1.2 - l);
    finalColor = vec4(clamp(c, 0.0, 1.0) * fade, 1.0);
}
