#version 440
// Rebuild the bundled Qt 6 shader with qsb --qt6 --qsbversion 64 -o progress.frag.qsb progress.frag
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 dimensions;
    float rounding;
    vec4 tint;
    float cycle;
    int style;
    int rimStyle;
    float rimWidth;
};

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 halfSize = dimensions * 0.5;
    float radius = min(rounding, min(halfSize.x, halfSize.y));
    vec2 d = abs((uv - 0.5) * dimensions) - halfSize + radius;
    float distanceToEdge = length(max(d, 0.0)) + min(max(d.x, d.y), 0.0) - radius;
    float aa = max(fwidth(distanceToEdge), 0.01);
    float alpha = (1.0 - smoothstep(-aa, 0.0, distanceToEdge)) * qt_Opacity;
    float rim = smoothstep(-rimWidth - aa, -rimWidth, distanceToEdge);
    if (style < 0 && rim <= 0.0) discard;
    float travel = uv.x - cycle;
    float light = 0.10 + 0.10 * cos(6.283185 * travel);
    if (style == 1) {
        float crest = 0.43 + 0.14 * sin(12.56637 * travel);
        light = 0.04 + 0.15 * smoothstep(crest - 0.03, crest, uv.y)
                     + 0.12 * smoothstep(crest + 0.17, crest + 0.20, uv.y);
    } else if (style == 2) {
        float stripe = abs(fract(travel) - 0.5);
        light = 0.08 + 0.38 * (1.0 - smoothstep(0.0, 0.12, stripe));
    } else if (style == 3) {
        float edge = exp(-abs(distanceToEdge) * 0.55);
        light = 0.06 + edge * (0.30 + 0.20 * cos(6.283185 * cycle));
    } else if (style == 4) {
        vec2 grid = vec2(travel * 12.0, uv.y * 3.0);
        vec2 cell = mod(floor(grid), vec2(12.0, 3.0));
        vec2 center = 0.25 + 0.5 * fract(sin(vec2(dot(cell, vec2(19,71)), dot(cell, vec2(31,11)))) * 437.13);
        float dotDistance = length((fract(grid) - center) * dimensions / vec2(12.0, 3.0));
        light = 0.08 + 0.42 * (1.0 - smoothstep(0.5, 1.6, dotDistance));
    }
    vec3 color = tint.rgb * 0.48 + light;
    if (rimStyle > 0 && rim > 0.0) {
        float angle = atan(uv.y - 0.5, uv.x - 0.5) / 6.283185;
        float phase = fract(angle - cycle);
        vec3 rimColor;
        if (rimStyle == 1) {
            float comet = pow(phase, 5.0);
            rimColor = mix(tint.rgb * 0.42 + 0.08, tint.rgb * 0.45 + 0.55, comet);
        } else if (rimStyle == 2) {
            float pulse = 0.5 + 0.5 * cos(6.283185 * cycle);
            rimColor = tint.rgb * (0.6 + 0.3 * pulse) + 0.12 + 0.16 * pulse;
        } else {
            vec3 spectrum = 0.52 + 0.48 * cos(6.283185 * (phase + vec3(0.0, 0.67, 0.33)));
            rimColor = mix(spectrum, tint.rgb, 0.30);
        }
        color = mix(color, rimColor, style < 0 ? 1.0 : rim);
    }
    if (style < 0) alpha *= rim;
    fragColor = vec4(color * alpha, alpha);
}
