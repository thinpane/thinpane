// A pane of glass with colours flowing inside, ray traced for each pixel.
#ifdef GL_FRAGMENT_PRECISION_HIGH
precision highp float;
#else
precision mediump float;
#endif

uniform vec2 size;
uniform float time;
uniform mat3 turn; // From the pane's space to the world's

const vec3 HALF = vec3(.74, 1., .042);
const float BEVEL = .018, ROUND = .235;
const float CAMERA = 5.5, FIELD = 1.25;
const float REFRACTION = 1.5;
const vec3 BACKGROUND = vec3(.00169, .00197, .00294); // #0E0F12

// Coral at the top to violet at the bottom, drifting
vec3 colors(vec2 p) {
  float t = .5 - p.y * .47 + .13 * sin(p.x * 1.7 + p.y * 1.1 + time * .55)
    + .1 * sin(p.y * 2.3 - p.x - time * .38);
  t = clamp(t, 0., 1.);
  vec3 coral = vec3(1., .333, .246), pink = vec3(.89, .227, .456), violet = vec3(.407, .198, 1.);
  return t < .5 ? mix(coral, pink, t * 2.) : mix(pink, violet, t * 2. - 1.);
}

// Folds of light
vec3 silk(vec2 p) {
  float s = time * .22;
  vec2 q = p + vec2(.34 * sin(p.y * 1.7 + s * 1.3) + .16 * sin(p.y * 3.1 - s * 1.7),
                    .3 * sin(p.x * 1.9 - s) + .12 * sin(p.x * 3.7 + s * 1.9));
  float phase = q.x * 3.45 + q.y * 2.645 - s * 2.6 + 1.1 * sin(q.y * 1.6 - q.x + s);
  float fold = .5 + .5 * sin(phase);
  float line = pow(.5 + .5 * sin(phase + 1.), 14.);
  vec3 c = colors(q);
  return c * (.07 + .95 * fold * fold) + (c * .5 + .12) * line * .55;
}

// The distance to two edges that meet in a round corner
float corner(vec2 q, float r) {
  q += r;
  return min(max(q.x, q.y), 0.) + length(max(q, 0.)) - r;
}
float outline(vec2 p) { return corner(abs(p) - HALF.xy, ROUND); }
float distance_to_pane(vec3 p) { return corner(vec2(outline(p.xy), abs(p.z) - HALF.z), BEVEL); }

vec3 normal(vec3 p) {
  vec2 e = vec2(1., -1.) * .0015;
  return normalize(e.xyy * distance_to_pane(p + e.xyy) + e.yyx * distance_to_pane(p + e.yyx)
    + e.yxy * distance_to_pane(p + e.yxy) + e.xxx * distance_to_pane(p + e.xxx));
}

float strip(float k, float from, float to, float soft) {
  return smoothstep(from - soft, from + soft, k) * smoothstep(to + soft, to - soft, k);
}

// What the glass reflects: soft lights in front, and coloured ones on the sides
vec3 room(vec3 d) {
  float k = d.x + .42 * d.y, front = smoothstep(-.35, .25, d.z);
  float light = .05 + .9 * smoothstep(.55, .95, d.y);
  light += front * (1.5 * smoothstep(.79, .83, k) * smoothstep(1.25, .8, k)
    + 1.2 * strip(k, .7, .745, .012)
    + .9 * smoothstep(.62, .59, k) * smoothstep(.3, .6, k)
    + .8 * strip(k, -.8, -.35, .03));
  vec3 glow = colors(vec2(d.x * .6, d.y * 1.3)) * (3.4 * smoothstep(.1, .8, -d.x)
    + 2.6 * smoothstep(.3, .9, d.x) + 1.6 * smoothstep(.3, .9, -d.y));
  return vec3(.97, .985, 1.) * light + glow * (1. - .93 * front);
}

vec3 behind(vec3 p, vec3 d) {
  return mix(room(d), silk((p + d * .5).xy), smoothstep(.1, .6, -d.z));
}

float reflectance(float cosine) { return .04 + .96 * pow(1. - clamp(cosine, 0., 1.), 5.); }

// `edge` is set near the edges of the pane.
vec3 trace(vec2 pixel_at, inout bool edge) {
  float pixel = 2.2 * FIELD / size.y;
  vec3 ray = normalize(vec3((pixel_at * 2. - size) / size.y * FIELD, -CAMERA));
  // In the pane's own space
  vec3 o = vec3(0., 0., CAMERA) * turn, d = ray * turn;

  vec3 inverse = 1. / d, middle = -o * inverse, reach = abs(inverse) * (HALF + .02);
  vec3 enter = middle - reach, leave = middle + reach;
  float t = max(max(enter.x, enter.y), enter.z), far = min(min(leave.x, leave.y), leave.z);
  if (t >= far) return BACKGROUND;

  float closest = 1.;
  for (int i = 0; i < 40; i++) {
    float step_size = distance_to_pane(o + d * t);
    closest = min(closest, step_size);
    if (step_size < .0004 || t > far) break;
    t += step_size;
  }
  edge = edge || closest < pixel && outline((o + d * min(t, far)).xy) > -.05;
  float cover = smoothstep(pixel * .75, 0., closest);
  if (cover <= 0.) return BACKGROUND;

  vec3 p = o + d * t, n = normal(p);
  float reflected = reflectance(-dot(d, n));
  vec3 color = reflected * room(turn * reflect(d, n));
  float left = 1. - reflected;
  d = refract(d, n, 1. / REFRACTION);
  p -= n * .002;
  // Bounces inside
  for (int bounce = 0; bounce < 3; bounce++) {
    float s = .001;
    for (int i = 0; i < 30; i++) {
      float step_size = -distance_to_pane(p + d * s);
      if (step_size < .0004) break;
      s += step_size;
    }
    p += d * s;
    n = normal(p);
    vec3 world = turn * p;
    float milk = 1. - exp(-.38 * s);
    color += left * milk * (.16 + .45 * colors(world.xy) * smoothstep(.1, .6, s));
    left *= 1. - milk;

    vec3 leaving = refract(d, -n, REFRACTION);
    float inside = 1.;
    if (dot(leaving, leaving) > 0.) {
      inside = reflectance(dot(leaving, n));
      vec3 out_direction = turn * leaving;
      vec3 seen = behind(world, out_direction);
      if (abs(n.z) < .999) {
        // At the edges, each colour bends a little differently.
        vec3 bend = turn * (leaving - d) * .045;
        seen.r = behind(world, normalize(out_direction - bend)).r;
        seen.b = behind(world, normalize(out_direction + bend)).b;
      }
      color += left * (1. - inside) * seen;
    }
    left *= inside;
    if (left < .002) break;
    d = reflect(d, -n);
    p -= n * .002;
  }
  // Softens what is too bright
  color = mix(color, .72 + .28 * (1. - exp(-(color - .72) / .28)), step(.72, color));
  return mix(BACKGROUND, color, cover);
}

void main() {
  vec2 at = gl_FragCoord.xy;
  bool edge = false;
  vec3 color = trace(at, edge);
  // Only the edges need more samples.
  if (edge) {
    color = (trace(at + vec2(.125, .375), edge) + trace(at + vec2(-.375, .125), edge)
      + trace(at + vec2(.375, -.125), edge) + trace(at + vec2(-.125, -.375), edge)) * .25;
  }
  color = pow(color, vec3(1. / 2.2));
  // A bit of noise hides the steps in the gradients.
  color += (fract(sin(dot(at, vec2(12.9898, 78.233))) * 43758.5) - .5) / 255.;
  gl_FragColor = vec4(color, 1.);
}
