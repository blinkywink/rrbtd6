// map / models: an evening grade (warm light, blue shadows).
vec4 rtd6_fragment(vec4 stock) {
    float l = dot(stock.rgb, vec3(0.299, 0.587, 0.114));
    vec3 graded = mix(vec3(0.20, 0.22, 0.38) * l, stock.rgb * vec3(1.08, 0.94, 0.80), smoothstep(0.15, 0.7, l));
    return vec4(graded, stock.a);
}
