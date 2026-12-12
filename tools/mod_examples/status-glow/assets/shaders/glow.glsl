// glow texel: r = stacks / 8, g = seconds left / 5, b = pulse phase offset, a = 255 when used.
vec4 rtd6_fragment(vec4 stock) {
    if (rtd6_kind != 1.0 || rtd6_slot < 0.0) return stock;   // bloons with a slot only
    vec4 g = glow_slot(rtd6_slot);
    if (g.a == 0.0) return stock;
    float period = 60.0 - 45.0 * g.r;                         // ticks per pulse: faster with stacks
    float pulse = 0.5 + 0.5 * sin(6.2832 * (rtd6_phase(period) + g.b));
    float edge = 0.0;                                         // rim from the sprite's own alpha
    for (int k = 0; k < 4; k++) {
        float a = float(k) * 1.5708;
        edge += 1.0 - texture2D(Texture, rtd6_uv + vec2(cos(a), sin(a)) * 0.004).a;
    }
    vec3 col = Glow.rgb * (0.4 + 0.6 * pulse) * (0.5 + 0.5 * g.g);
    return vec4(stock.rgb + col * (0.35 + edge * 0.25) * stock.a, stock.a);
}
