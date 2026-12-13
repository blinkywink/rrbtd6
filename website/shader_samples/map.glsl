// map: opaque, so alpha is ignored; discard cuts holes. Stripes across the map's solid parts.
vec4 rtd6_fragment(vec4 stock) {
    if (fract(rtd6_world.x / 12.0) < 0.2) discard;
    return stock;
}
