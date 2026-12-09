// particles (vertex): effects drift a little with their height, as in a breeze.
vec3 rtd6_vertex(vec3 p) {
    return p + vec3(0.04 * p.y, 0.0, 0.0);
}
