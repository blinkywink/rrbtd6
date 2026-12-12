// First Person: block materials, marked by their texture's alpha (blocks/make.py); every other
// model draws stock.
// - Crack overlays (alpha 26): clear but for the cracks.
// - Glass (alpha 128): models are drawn opaque, so instead of blending, the pane skips every
//   other screen pixel in a checkerboard and what's behind shows through.
// - Gold (alpha 200): a sun highlight and a sky reflection. The hook isn't told where the camera
//   is, so the script sends the view (`Look`: yaw, pitch, tan(fov / 2)) and each pixel's view
//   ray is rebuilt from its place on screen (the map view: the window less the shop panel).
vec4 rtd6_fragment(vec4 stock) {
    float a = texture2D(Texture, rtd6_uv).a;
    if (a > 0.05 && a < 0.15) discard;   // a crack overlay's clear texels (alpha 26)
    if (a > 0.3 && a < 0.7) {
        vec2 p = floor(gl_FragCoord.xy);
        if (mod(p.x + p.y, 2.0) < 1.0) discard;
        return stock;
    }
    if (a > 0.72 && a < 0.86) {
        vec2 s = gl_FragCoord.xy * rtd6_screen.zw;
        float vw = 0.84375;                        // 3240 of the 3840 canvas units
        float sx = (s.x - vw * 0.5) / (vw * 0.5);
        float sy = s.y * 2.0 - 1.0;
        float aspect = rtd6_screen.x * vw / rtd6_screen.y;
        float yaw = Look.x;
        float pitch = Look.y;
        vec3 f = vec3(sin(yaw) * cos(pitch), sin(pitch), cos(yaw) * cos(pitch));
        vec3 r = vec3(cos(yaw), 0.0, -sin(yaw));
        vec3 u = vec3(-sin(pitch) * sin(yaw), cos(pitch), -sin(pitch) * cos(yaw));
        vec3 d = normalize(f + r * (sx * Look.z * aspect) + u * (sy * Look.z));
        vec3 n = normalize(rtd6_normal * vec3(1.0, 1.0, -1.0));   // (model normals have z flipped)
        // A glint off the sun, and one off a key light over the viewer's right shoulder (so gold
        // shines from every side); a metal's reflection: dark ground below, bright sky above.
        vec3 sun = normalize(vec3(0.35, 0.85, -0.4));
        vec3 key = normalize(u * 0.3 + r * 0.2 - f);
        float spec = pow(max(dot(n, normalize(sun - d)), 0.0), 48.0)
                   + 0.9 * pow(max(dot(n, normalize(key - d)), 0.0), 40.0);
        float sky = clamp(reflect(d, n).y * 0.5 + 0.5, 0.0, 1.0);
        vec3 c = stock.rgb * (0.45 + 0.9 * sky) + spec * vec3(1.0, 0.93, 0.7);
        return vec4(min(c, vec3(1.0)), 1.0);
    }
    return stock;
}
