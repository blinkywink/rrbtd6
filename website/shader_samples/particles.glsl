// particles: effects turn icy blue; additive ones (RTD6_BLEND 1) stay as they are.
vec4 rtd6_fragment(vec4 stock) {
#if RTD6_BLEND == 1
    return stock;
#else
    float l = dot(stock.rgb, vec3(0.299, 0.587, 0.114));
    return vec4(mix(stock.rgb, l * vec3(0.55, 0.75, 1.0), 0.8), stock.a);
#endif
}
