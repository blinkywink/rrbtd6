// models: towers, heroes and MOAB-class bloons in greyscale (alpha is always 1).
vec4 rtd6_fragment(vec4 stock) {
    float l = dot(stock.rgb, vec3(0.299, 0.587, 0.114));
    return vec4(vec3(l), 1.0);
}
