// Sprite Tint: bloons, projectiles and effects turn a little warmer and darken towards the
// map's edges. `stock` is the colour the game would draw; `rtd6_world` is the pixel's place on
// the map (Unity x, height, z).
vec4 rtd6_fragment(vec4 stock) {
    vec3 warm = stock.rgb * vec3(1.10, 0.96, 0.82);
    float edge = length(rtd6_world.xz / vec2(150.0, 115.0));
    float shade = 1.0 - 0.4 * smoothstep(0.45, 1.1, edge);
    return vec4(warm * shade, stock.a);
}
