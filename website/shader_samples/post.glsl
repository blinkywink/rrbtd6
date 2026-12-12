// post: the finished world view (never the HUD), darker towards its edges.
vec4 rtd6_fragment(vec4 stock) {
    vec2 d = rtd6_uv - vec2(0.5);
    float v = 1.0 - 0.6 * smoothstep(0.35, 0.75, length(d * vec2(1.0, 0.8)));
    return vec4(stock.rgb * v, 1.0);
}
