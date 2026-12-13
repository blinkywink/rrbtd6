// sprites: bloons your script gave a slot (rtd6_kind 1) at half opacity; glows and beams untouched.
vec4 rtd6_fragment(vec4 stock) {
#if RTD6_ADDITIVE == 1
    return stock;
#else
    if (rtd6_kind > 0.5) return vec4(stock.rgb, stock.a * 0.5);
    return stock;
#endif
}
