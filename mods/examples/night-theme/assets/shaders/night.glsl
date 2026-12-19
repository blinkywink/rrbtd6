// Night Theme: the colour the game would draw (`stock`), cooled and dimmed towards blue, a little
// darker at the map's edges. `rtd6_world` is the pixel's place on the map (Unity x, height, z).
vec4 rtd6_fragment(vec4 stock) {
    vec3 night = stock.rgb * vec3(0.78, 0.86, 1.08);
    float edge = length(rtd6_world.xz / vec2(150.0, 115.0));
    float shade = 1.0 - 0.3 * smoothstep(0.5, 1.15, edge);
    return vec4(night * shade, stock.a);
}
