#version 440
// Rebuild the Qt package and the matching software frames with scripts/bake-weather.sh.
layout(location = 0) in vec2 qt_TexCoord0;
layout(location = 0) out vec4 fragColor;
layout(std140, binding = 0) uniform buf {
    mat4 qt_Matrix;
    float qt_Opacity;
    vec2 dimensions;
    float rounding;
    float seconds;
    int scene;
    float daylight;
    float mirrorSky;
};
layout(binding = 1) uniform sampler2D lattice;

const vec2 sourcePos = vec2(0.801, 0.222);
const vec3 ice = vec3(0.72, 0.86, 1.0);
float sat(float v) { return clamp(v, 0., 1.); }
float sq(float v) { return v*v; }
float bell(float v) { return exp(-v*v); }
float hash(vec2 p) {
    vec3 v = fract(p.xyx * vec3(.1031,.1030,.0973));
    v += dot(v, v.yzx + 33.33);
    return fract((v.x + v.y) * v.z);
}

// Each texel carries the same lattice point in two successive Z slices.
// The extra row and column make bilinear interpolation continuous at the seam.
float noise3(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f*f*(3.-2.*f);
    vec2 uv = (mod(i.xy + i.z * vec2(37.,17.), 256.) + f.xy + .5) / 257.;
    vec2 v = texture(lattice, uv).rg;
    return mix(v.r, v.g, f.z);
}
float vapor(vec3 p) {
    float n = .52 * noise3(p);
    p = p.yzx * 2.07 + 17.3;
    n += .27 * noise3(p);
    p = p.zxy * 2.03 - 11.8;
    n += .14 * noise3(p);
    return n + .07 * noise3(p.yxz * 2.11);
}

float stars(vec2 p, float scale, float t) {
    vec2 g = p*scale + vec2(t*.023, 0.);
    vec2 id = floor(g);
    float r = hash(id);
    vec2 q = fract(g) - .15 - .7*vec2(hash(id+13.),hash(id+23.));
    float d = length(q)*32.;
    return step(.60,r) * (.61+.36*sin(t*(1.+r)+r*217.)) *
        (bell(d) + .24*bell(d*.36) + .28*bell(q.x*95.)*bell(q.y*12.));
}

vec3 clearSky(vec2 p, float t) {
    vec2 q = p - sourcePos;
    float r = length(q);
    float h = sat(p.y * 1.42);
    if (daylight > .5) {
        // Blue extinction toward the zenith and warm forward scattering.
        vec3 sky = mix(vec3(.028,.205,.565), vec3(.18,.65,.98), sqrt(h));
        sky = mix(sky, vec3(.95,.83,.69), h*h*h*.84);
        float a = atan(q.y, q.x);
        float beams = .45 + .26*sin(13.*a+.26*t) + .17*sin(23.*a-.16*t)
                           + .12*cos(41.*a+.31*t);
        sky += vec3(1.,.84,.48) * (.24*beams*exp(-3.*r) + .5*exp(-6.2*r));
        sky += vec3(1.,.72,.32) * (.47*bell(r/.104)+.32*bell((r-.059)/.014));
        vec2 axis = vec2(-.82,.572);
        sky += vec3(.24,.45,.55)*(.24*bell(length(q-axis*.22)/.025)
             + .18*bell((length(q-axis*.41)-.051)/.006));
        float z = sqrt(max(0., 1.-sq(r/.055)));
        return mix(sky, vec3(1.,.895+.105*z,.63+.36*z), 1.-smoothstep(.053,.057,r));
    }
    vec3 sky = mix(vec3(.012,.022,.098), vec3(.134,.255,.50), h);
    sky += vec3(.14,.087,.24) * vapor(vec3(p*vec2(4.,8.),3.)) * bell((p.y+.39*p.x-.42)/.19);
    sky += ice*(stars(p,28.,t)*.63+stars(p+7.,14.,t*1.43));
    float cycle = mod(t+4.,13.);
    vec2 tail = p-vec2(.68-cycle*.68,.06+cycle*.3);
    float along = dot(tail,vec2(.915,-.404));
    sky += ice * bell(dot(tail,vec2(.404,.915))/.0014)*bell(along/.11)
         * smoothstep(-.004,0.,along)*smoothstep(0.,.13,cycle)*(1.-smoothstep(.52,.88,cycle));
    sky += ice*(.29*bell(r/.145)+.28*bell(r/.079));
    vec2 disc = q/.061;
    vec3 normal = vec3(disc, sqrt(max(0.,1.-dot(disc,disc))));
    float sun = dot(normal,normalize(vec3(-.82,-.38,-.42)));
    float rock = .71+.45*vapor(normal*4.7)+.1*noise3(normal*34.);
    vec3 moon = vec3(.116,.174,.26) + ice*.07*normal.z;
    moon += vec3(.98,.955,.85)*rock*smoothstep(-.025,.055,sun)*(.62+.47*sat(sun));
    return mix(sky,moon,1.-smoothstep(.059,.062,r));
}

// Integrate two drifting volumes back to front. Probe the density along
// the light direction for shadowing, with silver lining on thin edges.
vec3 cloudBank(vec3 sky, vec2 p, float t, float front, float flash) {
    bool fair = scene == 1;
    bool dark = scene == 4 || scene == 6;
    float base = fair ? mix(.35,.53,front) : mix(.12,.32,front);
    float band = (p.y-base)*mix(5.7,4.7,front);
    float scale = mix(5.7,3.8,front);
    vec3 ray = vec3((p.x - t*mix(.009,.019,front))*scale + 28.*front, band*1.28, 8.+front*13.);
    float backlight = bell(length((p-sourcePos)*vec2(1.,1.25))/.31);
    vec3 shadow = mix(vec3(.062,.089,.174),vec3(.39,.54,.73),daylight);
    vec3 light = mix(vec3(.44,.57,.79),vec3(1.,.963,.87),daylight);
    if (dark) {
        shadow *= .43;
        light = mix(light,ice,.41) * (scene == 6 ? .44 : .63);
    }
    if (scene == 5) { light = mix(light,ice,.45); shadow += .045; }
    vec3 illumination = vec3(.51,.64,1.)*flash*bell(length(p-vec2(.72,.13))/.24);
    for (int i=0; i<7; ++i) {
        float z = 1.-float(i)/3.;
        vec3 point = ray + vec3(z*.09, z*.16, z+t*.017);
        float mass = vapor(point);
        float density = mass - .19*z*z - .095*band*band - (fair ? .39 : .245);
        if (fair) density -= .28*bell(length(p-sourcePos)/.115);
        if (density > 0.) {
            float sunward = vapor(point+vec3(.12,-.29,.08));
            float diffuse = sat(.52 + 2.9*(mass-sunward) - .46*band - .74*density);
            float rim = exp(-density*8.) * (.17+.43*backlight) * sat(.55-band);
            vec3 lit = mix(shadow,light,diffuse) + rim*light + illumination*(.56+mass);
            sky = mix(sky,lit,1.-exp(-density*4.3));
        }
    }
    return sky;
}

vec3 fog(vec2 p, float t) {
    vec3 haze = mix(vec3(.12,.19,.30),vec3(.40,.52,.66),daylight);
    float lamp = bell(length(p-sourcePos)/.31);
    for (int i=0;i<3;++i) {
        float f = float(i), dir = i==1 ? -1. : 1.;
        vec2 q = vec2(p.x+dir*t*(.012+.008*f),p.y+dir*.15*p.x);
        float n = vapor(vec3(q*vec2(3.+f,11.+f),5.*f+.038*t));
        float wisp = bell((q.y - .23*f + .33*(n-.5))/.18);
        haze += ice*(wisp*.23*n + .08*n + .08*lamp);
        haze *= 1.-.16*wisp*(1.-n);
    }
    return haze+vec3(1.,.89,.71)*lamp*(.14+.09*daylight);
}

// Work in wind-aligned cells so streaks stay attached to their trajectories.
float precipitation(vec2 p, float t, float layer, bool snow) {
    float near = layer*.5;
    float wind = scene == 6 ? .36 : .19;
    float speed = snow ? .063 : .81;
    float scale = mix(21.,7.,near)*(scene == 6 ? 1.45 : 1.);
    vec2 g = vec2(p.x + wind*p.y, p.y-t*speed*(.48+near))*scale + layer*57.;
    vec2 id = floor(g);
    float seed = hash(id);
    vec2 q = fract(g)-.25-.50*vec2(seed,hash(id+7.));
    if (snow) {
        q.x += .175*sin(t*(.81+seed)+seed*90.);
        float d = length(q)*mix(46.,14.,near);
        float bokeh = bell(d*.49);
        return (.14+.52*seed)*(bell(d)+near*.25*bokeh+.19*near*bell((d-1.03)/.31));
    }
    float streak = bell(q.y/(.12+.08*seed));
    return (.12+.37*seed)*streak*(bell(q.x*33.)+near*.3*bell(q.x*12.));
}
float droplets(vec2 p) {
    vec2 g = p*11.;
    float seed = hash(floor(g));
    vec2 q = (fract(g)-.25-.5*vec2(hash(floor(g)+19.),seed))/(.04+.11*seed);
    q.y *= .83;
    float r = length(q);
    return step(.61,seed) * (1.-smoothstep(.07,.16,min(p.y,abs(p.y-.59)))) *
        (.86*bell(length(q+vec2(.28,.55))/.25)+.36*bell((r-.88)/.13)*sat(q.y)-.17*bell(r));
}

float bolt(vec2 p, float branch, float seed) {
    float y = p.y-.073-.102*abs(branch);
    float jitter = noise3(vec3(y*35.,seed,branch))*.056 + noise3(vec3(y*131.,seed,branch))*.018;
    float fork = .76-.26*.102 + noise3(vec3(.102*35.,seed,0.))*.056
               + noise3(vec3(.102*131.,seed,0.))*.018-.04;
    float x = .76-.26*y+jitter-.04;
    if (branch != 0.) x = fork + (.51*branch-.2)*y + (jitter-.04)*smoothstep(0.,.04,y);
    float endY = branch == 0. ? .365 : .163;
    float d = abs(p.x-x)/(branch==0. ? .0023 : .0011);
    return smoothstep(0.,.025,y)*(1.-smoothstep(endY*.57,endY,y))*(bell(d)+.45*bell(d*.22)+.21*bell(d*.061));
}

void main() {
    vec2 uv = qt_TexCoord0;
    vec2 halfSize = dimensions*.5;
    float radius = min(rounding,min(halfSize.x,halfSize.y));
    vec2 edge = abs((uv-.5)*dimensions)-halfSize+radius;
    float dist = length(max(edge,0.))+min(max(edge.x,edge.y),0.)-radius;
    float alpha = (1.-smoothstep(-max(fwidth(dist),.01),0.,dist))*qt_Opacity;
    vec2 p = vec2(mix(uv.x,1.-uv.x,mirrorSky),uv.y*dimensions.y/max(dimensions.x,1.));
    float t = seconds;
    vec3 color = clearSky(p,t);
    if (scene == 3) color = fog(p,t);
    else if (scene != 0) {
        float time = mod(t+.5,8.3)-.5;
        float flash = scene==6 ? .72*bell(time/.095)+.47*bell((time-.24)/.074)+.28*bell((time-4.5)/.14) : 0.;
        if (scene != 1) color = mix(color, ice*(.14+daylight*.29), .78);
        color = cloudBank(color,p,t,0.,flash);
        color = cloudBank(color,p,t,1.,flash*.58);
        if (flash > .01) {
            float seed = floor((t+.5)/8.3)+3.;
            color += vec3(.72,.82,1.)*flash*(bolt(p,0.,seed)+bolt(p,1.,seed)+bolt(p,-1.,seed));
        }
        if (scene >= 4) {
            float rain = precipitation(p,t,0.,scene==5) + precipitation(p,t,1.,scene==5)
                       + precipitation(p,t,2.,scene==5);
            color += ice*rain;
            if (scene != 5) color += vec3(droplets(p));
        }
    }
    color *= 1.-.22*smoothstep(.35,.8,length(p-vec2(.56,.23)));
    fragColor = vec4(clamp(color,0.,1.)*alpha,alpha);
}
