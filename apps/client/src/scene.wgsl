struct Camera { vp: mat4x4f, eye: vec4f }
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var path_texture: texture_2d<f32>;
struct Out {
    @location(4) lighting: vec3f,
    @location(3) @interpolate(flat) material: u32,
    @builtin(position) clip: vec4f,
    @location(0) point: vec3f,
    @location(1) normal: vec3f,
    @location(2) tint: vec3f,
}
@vertex fn vs(@location(0) p: vec3f, @location(1) n: vec3f, @location(2) id: u32, @location(3) lighting: vec3f) -> Out {
    var colors = array<vec3f,8>(vec3f(0.), vec3f(.56,.19,.09), vec3f(.96,.68,.38),
        vec3f(.35,.61,.17),vec3f(1.0,.76,.14),vec3f(.17,.064,.035),
        vec3f(.034,.32,.24),vec3f(.93,.27,.06));
    return Out(lighting,id,camera.vp * vec4f(p,1.),p,n,colors[id]);
}
@fragment fn fs(i:Out)->@location(0) vec4f {
    let light = max(dot(i.normal,normalize(vec3f(.5,.8,.36))),0.);
    let cell = floor((i.point-i.normal*.002)*12.);
    let grain = fract(sin(dot(cell,vec3f(37.1,17.3,9.7)))*4375.5);
    let lamp = pow(i.lighting.y, 3.);
    let sky = i.lighting.x*i.lighting.x;
    let direct = (vec3f(.70,.62,.56)*light*sky + vec3f(.20,.24,.31)*(.32+.68*sky))*i.lighting.z;
    var tint = i.tint;
    if i.material == 2u {
        var uv = i.point.xz;
        if abs(i.normal.x) > .5 { uv = vec2f(i.point.z,-i.point.y); }
        if abs(i.normal.z) > .5 { uv = vec2f(i.point.x,-i.point.y); }
        let texel = vec2i(fract(uv)*vec2f(textureDimensions(path_texture)));
        tint = textureLoad(path_texture,texel,0).rgb;
    }
    let tex = fract(i.point);
    let uvw = min(tex,vec3f(1.)-tex)+abs(i.normal);
    let edge = min(uvw.x,min(uvw.y,uvw.z));
    let frame = select(.22,1.,edge>.085);
    let bulb = mix(vec3f(.13,.04,.018),vec3f(1.,.71,.16),frame);
    let bevel = select(.86,1.,edge>.018 || i.material==3u);
    let shaded = tint * (direct + lamp*vec3f(.65,.39,.12)) * (.85+.30*grain)*bevel;
    let c = select(shaded/(vec3f(1.)+.22*shaded),bulb,i.material==4u);
    let mist = smoothstep(18.,58.,distance(i.point,camera.eye.xyz));
    return vec4f(mix(c,vec3f(.39,.75,.94),mist),1.);
}
