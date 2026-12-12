// particles: effects glow a little warmer; additive ones (RTD6_BLEND 1) stay as they are.
vec4 rtd6_fragment(vec4 stock) {
#if RTD6_BLEND == 1
    return stock;
#else
    return vec4(stock.rgb * vec3(1.15, 0.95, 0.75), stock.a);
#endif
}
