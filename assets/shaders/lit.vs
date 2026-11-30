#version 330
// Общий вершинный шейдер: статика (лайтмапа на UV2), динамика, персонажи.
in vec3 vertexPosition;
in vec2 vertexTexCoord;
in vec2 vertexTexCoord2;
in vec3 vertexNormal;
in vec4 vertexTangent;

uniform mat4 mvp;
uniform mat4 matModel;
uniform mat4 matNormal;

out vec3 fragPos;
out vec2 fragUV;
out vec2 fragUV2;
out vec3 fragNormal;
out vec4 fragTangent;

void main() {
    vec4 wp = matModel * vec4(vertexPosition, 1.0);
    fragPos = wp.xyz;
    fragUV = vertexTexCoord;
    fragUV2 = vertexTexCoord2;
    fragNormal = normalize((matNormal * vec4(vertexNormal, 0.0)).xyz);
    fragTangent = vec4(normalize((matModel * vec4(vertexTangent.xyz, 0.0)).xyz), vertexTangent.w);
    gl_Position = mvp * vec4(vertexPosition, 1.0);
}
