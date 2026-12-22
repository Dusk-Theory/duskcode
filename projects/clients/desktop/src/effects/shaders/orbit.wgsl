fn mainImage(uv: vec2f, time: f32) -> vec4f {
    let p = (uv - vec2f(fract(time/40.0),0.47)) * data[0].xy / data[0].y;
    let star = exp(-16.*length(p)) + exp(-85.*abs(p.x*p.y)-5.*length(p));
    let night = vec3f(0.35,0.34,0.82);
    return vec4f(mix(night,vec3f(1.,0.83,0.59),min(star,1.)),0.14+star);
}
