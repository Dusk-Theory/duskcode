fn mainImage(uv: vec2f, time: f32) -> vec4f {
    let x = uv.x * 6.0;
    let y = uv.y + 0.15*sin(x + time*0.34) + 0.08*cos(1.7*x - time*0.27);
    let veil = exp(-12.0*(y-0.58)*(y-0.58));
    let tint = mix(vec3f(0.31,0.65,0.9),vec3f(0.72,0.38,0.94),uv.x);
    return vec4f(tint, veil * (0.32 + 0.12*sin(x*2.7 + time*0.4)));
}
