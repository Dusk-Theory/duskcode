void mainImage(out vec4 color, in vec2 fragCoord) {
    vec2 uv = fragCoord / iResolution.xy;
    float d = length(uv - vec2(0.5 + 0.32*cos(iTime*0.3),0.2));
    color = vec4(0.97,0.56,0.32,0.55*exp(-5.0*d*d));
}
