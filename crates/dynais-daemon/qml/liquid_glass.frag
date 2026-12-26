#version 440
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 dimensions;
    vec2 focusPoint;
    vec4 tint;
    vec4 accent;
    float rounding;
    float unit;
    float density;
    float lightMode;
};
float sq(float x) { return x*x; }
float band(float x, float width) { return exp(-sq(x/width)); }

// Refract an analytic light field. The compositor owns the background pixels.
// Fit the bevel to the actual rounded rectangle, including square Metro corners.
void main() {
    vec2 size = max(dimensions,vec2(1.));
    vec2 p = (qt_TexCoord0 - .5)*size;
    float radius = min(rounding,.5*min(size.x,size.y));
    vec2 edge = abs(p)-size*.5+radius;
    float depth = radius-length(max(edge,0.))-min(max(edge.x,edge.y),0.);
    float aa = max(.25,fwidth(depth));
    float mask = smoothstep(0.,aa,depth);
    vec2 n2 = (max(edge.x,edge.y) > 0.)
        ? normalize(max(edge,0.) + .0001) : (edge.x>edge.y ? vec2(1.,0.) : vec2(0.,1.));
    n2 *= sign(p);
    float bevel = min(8.*unit, .24*min(size.x,size.y));
    float slope = 1.-smoothstep(0.,max(.001,bevel),depth);
    vec2 lens = .09*p/size + n2*(.91*slope);
    vec3 normal = vec3(lens,sqrt(max(.001,1.-dot(lens,lens))));
    vec3 ray = refract(vec3(0.,0.,-1.),normal,1./1.49);
    vec2 bent = qt_TexCoord0 - ray.xy*bevel*2.8/size;
    vec2 delta = (focusPoint-bent)*size;
    vec3 lamp = normalize(vec3(delta, max(32.*unit,.48*size.y)));
    float fresnel = .04+.96*pow(1.-normal.z, 4.);
    float y = bent.y-.18*sq(bent.x-focusPoint.x)-.12*focusPoint.y;
    float arch = .066*band(y,.22)+.021*band(y-.48,.065);
    float halo = .078*exp(-dot(delta,delta)/sq(94.*unit));
    float glint = pow(max(0.,dot(normal,normalize(lamp+vec3(0.,0.,1.)))),20.);
    float facing = dot(n2,normalize(vec2(-.46,-1.)+.68*(focusPoint-.5)));
    float highlight = .16+.58*max(facing,0.)+.36*max(-facing,0.)+.24*glint;
    float path = depth/max(unit,.01);
    vec3 prism = vec3(band(path-.72,.66),band(path-.94,.67),band(path-1.13,.78));
    vec3 rimTint = mix(vec3(.84,.94,1.), accent.rgb, .38);
    vec3 rim = highlight*prism + (.16*fresnel+.095*glint*slope)*rimTint;
    vec3 base = mix(tint.rgb,accent.rgb, .055+.075*band(y,.34));
    vec3 color = base+(arch+halo+.030*glint)*mix(vec3(.84,.92,1.),vec3(.26),lightMode);
    color += rim*(1.-.52*lightMode);
    color -= (.085+.15*lightMode)*band(path-2.25,1.2)*(.7-.3*facing);
    color -= lightMode*(.13*band(path-.6,.65)*max(-facing,0.)+.05*halo);
    float alpha = mix(density,1.,.74*slope)*mask*qt_Opacity;
    fragColor = vec4(clamp(color,0.,1.)*alpha,alpha);
}
