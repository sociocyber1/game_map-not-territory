#version 330
#include "common.glsl"
in vec3 fragPos;
in vec2 fragUV;
in vec2 fragUV2;
in vec3 fragNormal;
in vec4 fragTangent;

uniform sampler2D texture0;   // альбедо (a = глянец)
uniform sampler2D texture2;   // карта нормалей
uniform sampler2D lightmap;   // запечённый свет (UV2), кодировка (L/4)^(1/2.2)
uniform sampler2D envMap;     // эквиректангулярная панорама для отражений
uniform vec4 colDiffuse;

uniform int useLightmap;
uniform int useNormalMap;
uniform int useTexture;
uniform float lmScale;
uniform vec3 ambientColor;
uniform float glossScale;
uniform float specScale;
uniform vec3 emissive;
uniform float facadeGlow;     // альфа альбедо как маска светящихся окон
uniform float wet;            // мокрый асфальт: рябь от капель
uniform vec3 viewPos;
uniform float time;

#define MAXL 10
uniform int lightCount;
uniform vec4 lightPos[MAXL];    // xyz, w = радиус
uniform vec4 lightColor[MAXL];  // rgb * сила, w = 1 — свет квартиры, 0 — улицы
uniform vec4 lightDir[MAXL];    // xyz направление, w = cos конуса (-2 точечный, -3 направленный)

uniform float flash;            // вспышка молнии 0..1+
uniform vec3 flashDir;          // направление света молнии (в комнату)
uniform vec4 winRoom;           // окно комнаты: xmin, xmax, ymin, ymax
uniform vec4 winKitchen;
uniform float winPlaneZ;        // плоскость стекла
uniform float interior;         // 1 — внутри здания (окна-трафарет), 0 — улица

uniform float scanOn;
uniform float labeled;          // объект несёт ярлык Сигнета
uniform float labelStrength;
uniform vec3 fogColor;
uniform float fogDensity;
uniform float exposure;

out vec4 finalColor;

// окно как трафарет для света молнии: рама и импосты дают тени
float windowCookie(vec3 p) {
    if (interior < 0.5) return 1.0;
    float t = (winPlaneZ - p.z) / flashDir.z;
    if (t > 0.0) return 0.0;               // точка «за» стеклом
    vec3 q = p + flashDir * t;
    float c = 0.0;
    for (int k = 0; k < 2; k++) {
        vec4 w = (k == 0) ? winRoom : winKitchen;
        float panes = (k == 0) ? 3.0 : 2.0;
        if (q.x > w.x && q.x < w.y && q.y > w.z && q.y < w.w) {
            float u = (q.x - w.x) / (w.y - w.x) * panes;
            float v = (q.y - w.z) / (w.w - w.z);
            float fu = fract(u);
            float frame = smoothstep(0.0, 0.04, fu) * smoothstep(1.0, 0.96, fu);
            float tr = 1.0 - smoothstep(0.015, 0.0, abs(v - 0.72)) ;
            c = max(c, frame * tr);
        }
    }
    return c;
}

// рябь капель в лужах: процедурные кольца
vec3 ripples(vec2 p, float t) {
    vec3 n = vec3(0.0);
    for (int i = 0; i < 3; i++) {
        vec2 cell = floor(p * 2.0 + float(i) * 7.3);
        vec2 f = fract(p * 2.0 + float(i) * 7.3) - 0.5;
        float h = hash12(cell);
        float ph = fract(t * 0.9 + h);
        float r = length(f);
        float ring = sin((r - ph * 0.5) * 60.0) * smoothstep(0.5, 0.0, abs(r - ph * 0.5) * 8.0) * (1.0 - ph);
        n.xz += f / max(r, 1e-3) * ring * 0.25;
    }
    return n;
}

void main() {
    vec4 tex = (useTexture == 1) ? texture(texture0, fragUV) : vec4(1.0, 1.0, 1.0, 0.5);
    vec3 albedo = toLinear(tex.rgb * colDiffuse.rgb);
    float gloss = clamp(tex.a * glossScale, 0.0, 1.0);

    vec3 N = normalize(fragNormal);
    if (useNormalMap == 1) {
        vec3 T = normalize(fragTangent.xyz - N * dot(N, fragTangent.xyz));
        vec3 B = cross(N, T) * fragTangent.w;
        vec3 nm = texture(texture2, fragUV).xyz * 2.0 - 1.0;
        N = normalize(mat3(T, B, N) * nm);
    }
    if (wet > 0.0) {
        vec3 r = ripples(fragPos.xz, time);
        N = normalize(N + r * wet * gloss);
    }
    vec3 V = normalize(viewPos - fragPos);
    float NdotV = max(dot(N, V), 0.0);

    // --- рассеянный свет
    vec3 diffuse;
    if (useLightmap == 1) {
        vec3 lm = pow(texture(lightmap, fragUV2).rgb, vec3(2.2)) * 4.0;
        diffuse = lm * lmScale;
    } else {
        diffuse = ambientColor * (0.55 + 0.45 * N.y);
    }
    vec3 spec = vec3(0.0);
    float shin = mix(8.0, 256.0, gloss * gloss);
    bool inside = interior > 0.5;
    for (int i = 0; i < MAXL; i++) {
        if (i >= lightCount) break;
        // свет квартиры не светит сквозь стены на улицу, фонари — в квартиру
        if ((lightColor[i].w > 0.5) != inside) continue;
        vec3 L; float att;
        if (lightDir[i].w < -2.5) {
            L = -lightDir[i].xyz; att = 1.0;
        } else {
            vec3 d = lightPos[i].xyz - fragPos;
            float dist = length(d);
            float r = lightPos[i].w;
            if (dist > r) continue;
            L = d / dist;
            att = pow(clamp(1.0 - pow(dist / r, 4.0), 0.0, 1.0), 2.0) / (dist * dist + 1.0);
            if (lightDir[i].w > -1.5) {
                float c = dot(-L, normalize(lightDir[i].xyz));
                att *= smoothstep(lightDir[i].w, lightDir[i].w + 0.15, c);
            }
        }
        float ndl = max(dot(N, L), 0.0);
        vec3 col = lightColor[i].rgb * att;
        // статика получает рассеянный свет из лайтмапы; динамике — по-честному
        if (useLightmap == 0) diffuse += col * ndl;
        vec3 H = normalize(L + V);
        spec += col * pow(max(dot(N, H), 0.0), shin) * ndl * (shin + 8.0) / 25.0;
    }
    // молния: холодный свет сквозь окна
    if (flash > 0.001) {
        float ndl = max(dot(N, -flashDir), 0.0);
        float ck = windowCookie(fragPos);
        diffuse += vec3(0.75, 0.85, 1.0) * flash * ndl * ck * 2.2 + vec3(0.6, 0.7, 0.9) * flash * 0.08;
    }

    // --- отражения окружения (Max Payne 2: env-map на глянце)
    vec3 R = reflect(-V, N);
    vec3 env = toLinear(texture(envMap, equirect(R), (1.0 - gloss) * 6.0).rgb);
    float F = 0.04 + 0.96 * pow(1.0 - NdotV, 5.0);
    vec3 refl = env * (F * gloss * gloss) * specScale * (1.0 + flash * 2.0);

    vec3 color = albedo * diffuse + spec * specScale * mix(vec3(1.0), albedo, 0.2) * gloss + refl;
    color += emissive;
    if (facadeGlow > 0.0) color += albedo * tex.a * facadeGlow;

    // режим Scan: мир гаснет, истинный слой светится
    if (scanOn > 0.0) {
        float lum = dot(color, vec3(0.299, 0.587, 0.114));
        color = mix(color, vec3(lum) * vec3(0.55, 0.7, 0.8), scanOn * 0.85);
        if (labeled > 0.5) {
            float rim = pow(1.0 - NdotV, 2.0);
            float pulse = 0.6 + 0.4 * sin(time * 4.0);
            color += vec3(0.0, 0.7, 0.86) * (0.25 + rim * 1.6) * pulse * (1.15 - labelStrength) * scanOn;
        }
    }

    // туман (улица: дождевая дымка)
    float dist = length(viewPos - fragPos);
    float fog = 1.0 - exp(-fogDensity * dist);
    color = mix(color, fogColor, clamp(fog, 0.0, 1.0));

    finalColor = vec4(pow(tonemap(color * exposure), vec3(1.0 / 2.2)), 1.0);
}
