import { useEffect, useRef, useState } from "react";

/** The loading screens of the game are this wide for one of height. */
const PICTURE = 3;
const FRAME = 1000 / 30;
const BOLTS = 4;
/** Where the anomaly hangs, in shares of the window from the left and from the bottom. */
const RESTS = [0.72, 0.56] as const;
const DROPS = [0.5, 0.56] as const;

const CORNERS = "attribute vec2 at; void main() { gl_Position = vec4(at, 0.0, 1.0); }";
const PAINT = `
precision highp float;
uniform sampler2D picture;
uniform vec2 size, spot, door;
uniform float time, wide, pan, force, busy, zap, storm, empty;
uniform vec3 bolts[${BOLTS}];

float hash(vec2 p) { p = fract(p * vec2(123.34, 456.21)); p += dot(p, p + 45.32); return fract(p.x * p.y); }
float noise(vec2 p) {
  vec2 i = floor(p), f = fract(p); f = f * f * (3.0 - 2.0 * f);
  return mix(mix(hash(i), hash(i + vec2(1, 0)), f.x), mix(hash(i + vec2(0, 1)), hash(i + vec2(1, 1)), f.x), f.y);
}
float cloud(vec2 p) { return noise(p) * 0.5 + noise(p * 2.03 + 7.1) * 0.27 + noise(p * 4.1 + 3.7) * 0.15 + noise(p * 8.3) * 0.08; }

vec3 zone(vec2 p, float a) {
  // What is near the feet moves more than what is far away.
  float near = mix(1.5, 0.8, smoothstep(0.0, 0.5, p.y));
  float view = a / wide / 1.06;
  float x = 0.5 + pan * near * max(0.0, 1.0 - view) * 0.4 + (p.x / a - 0.5) * view;
  vec3 c = texture2D(picture, vec2(x, 0.5 + (p.y - 0.5) / 1.06)).rgb;
  return pow(c, vec3(0.86)) * 1.12;
}

// Ash in the wind: one flake in some of the cells.
float ash(vec2 p, float cells, float speed, float seed) {
  p = p * cells + vec2(time * speed + sin(time * 0.35 + p.y * 3.0) * 0.4, time * speed * 0.42);
  vec2 cell = floor(p); float luck = hash(cell + seed);
  vec2 at = vec2(0.5) + 0.33 * vec2(sin(time * 0.7 + luck * 40.0), cos(time * 0.9 + luck * 70.0));
  return step(0.80, luck) * smoothstep(0.09, 0.0, length(fract(p) - at)) * (0.4 + 0.6 * fract(luck * 17.0));
}

void main() {
  float a = size.x / size.y;
  vec2 p = gl_FragCoord.xy / size.y, q = p;

  // The anomaly bends what stands behind it, and slowly turns it.
  vec2 d = p - spot; float r = length(d), R = 0.165 + 0.018 * sin(time * 0.9);
  float pull = force * exp(-r * r / (R * R));
  float turn = pull * (0.95 + 0.25 * sin(time * 1.7 - r * 26.0));
  float c = cos(turn), s = sin(turn);
  q = spot + mat2(c, s, -s, c) * d * (1.0 - pull * 0.42);

  // Bolts: rings in the air.
  float rings = 0.0;
  for (int i = 0; i < ${BOLTS}; i++) {
    float age = bolts[i].z;
    if (age < 0.0 || age > 1.6) continue;
    vec2 e = p - bolts[i].xy; float far = length(e), front = age * 0.62;
    float ring = exp(-pow((far - front) * 22.0, 2.0)) * (1.0 - age / 1.6);
    q -= normalize(e + 1e-4) * ring * 0.035; rings += ring;
  }

  // The emission rolls over the sky from the door.
  float reach = storm * (a + 1.2), front = reach - length(p - door), inside = smoothstep(-0.02, 0.25, front) * step(0.001, storm);
  float edge = exp(-pow((front - 0.05) * 9.0, 2.0)) * step(0.001, storm) * (1.0 - smoothstep(0.85, 1.0, storm));
  q += normalize(p - door + 1e-4) * edge * 0.05;

  // Air this bent splits the light a little.
  float split = (pull * 0.010 + rings * 0.006 + edge * 0.01);
  vec3 col = split > 0.0004 ? vec3(zone(q + d * split * 3.0, a).r, zone(q, a).g, zone(q - d * split * 3.0, a).b) : zone(q, a);
  col = mix(col, vec3(0.055, 0.052, 0.042) + 0.05 * p.y, empty);

  // Fog lies on the ground and drifts.
  float mist = cloud(vec2(q.x * 1.5 - time * 0.035, q.y * 3.2 + time * 0.008) + cloud(q * 2.0 + time * 0.02) * 0.7);
  float low = smoothstep(0.85, 0.1, p.y) * smoothstep(0.32, 0.78, mist);
  col = mix(col, vec3(0.50, 0.46, 0.38), low * (0.30 + 0.12 * empty));

  // Dust caught by the anomaly, on tilted orbits.
  if (r < 0.42) {
    float dust = 0.0;
    for (int i = 0; i < 30; i++) {
      float n = float(i), h = hash(vec2(n, 3.1)), k = hash(vec2(n, 9.7));
      float way = 0.05 + 0.17 * h, turnd = time * (0.5 + 0.10 / way) * (0.6 + force * 0.5) + k * 6.283;
      vec2 o = vec2(cos(turnd) * way, sin(turnd) * way * 0.42 + (k - 0.5) * 0.16);
      o = mat2(0.94, 0.34, -0.34, 0.94) * o;
      float bit = smoothstep(0.0042 + 0.003 * h, 0.0005, length(d - o));
      dust += bit * (0.45 + 0.55 * sin(turnd)); // darker behind, lighter in front
    }
    col += dust * vec3(0.95, 0.78, 0.52) * min(1.0, force) * 0.85;
    // Its heart breathes light while something is being done.
    float heart = exp(-r * r / 0.012) * (0.10 * force + busy * (0.35 + 0.25 * sin(time * 2.4)));
    col += heart * vec3(1.0, 0.66, 0.25);
    // Struck by a bolt it goes off.
    if (zap > 0.01) {
      float way = atan(d.y, d.x), arcs = 0.0;
      for (int i = 0; i < 7; i++) {
        float n = float(i), jitter = floor(time * 22.0);
        float lean = n * 0.898 + hash(vec2(n, jitter)) * 0.7;
        float bend = (noise(vec2(r * 26.0 + n * 9.0, jitter)) - 0.5) * 1.1 + (noise(vec2(r * 80.0, jitter + n)) - 0.5) * 0.35;
        float off = abs(mod(way - lean - bend + 3.1416, 6.2832) - 3.1416) * r;
        arcs += 0.0011 / (off + 0.0009) * smoothstep(0.30 * zap + 0.05, 0.0, r);
      }
      col += zap * (arcs * vec3(0.62, 0.80, 1.0) + exp(-r * r / 0.02) * vec3(0.6, 0.75, 1.0) * 0.9);
    }
  }
  col += rings * 0.10;

  float grey = dot(col, vec3(0.3, 0.55, 0.15));
  vec3 red = mix(vec3(0.07, 0.012, 0.010), vec3(1.0, 0.36, 0.15), smoothstep(0.02, 0.85, grey * 1.25)) + vec3(0.34, 0.05, 0.01) * smoothstep(0.35, 1.1, p.y);
  col = mix(col, red, inside * 0.9) + edge * vec3(1.0, 0.42, 0.16) * 0.8;

  float flakes = ash(p, 9.0, 0.22, 1.0) * 0.8 + ash(p, 17.0, 0.30, 5.0) * 0.5;
  col += flakes * mix(vec3(0.62, 0.57, 0.48), vec3(1.0, 0.5, 0.2), inside) * 0.55;
  col += (hash(gl_FragCoord.xy + fract(time) * 61.0) - 0.5) * 0.035;
  gl_FragColor = vec4(col, 1.0);
}`;

interface Wish {
  /** Nobody looks, or the game needs the PC: finish what is moving, then stand still. */
  live: boolean;
  /** The pointer is on the way in. */
  near: boolean;
  dropping: boolean;
  busy: boolean;
  /** The game runs: an emission. */
  storm: boolean;
}

/** The Zone behind everything, alive while the player looks at it. A click throws a bolt. */
export function Zone(props: { src: string | null; dim: boolean } & Wish) {
  const canvas = useRef<HTMLCanvasElement>(null);
  const wish = useRef<Wish>(props);
  const wake = useRef(() => {});
  const show = useRef((_: HTMLImageElement | null) => {});
  const [plain, setPlain] = useState(false);
  const [ready, setReady] = useState(false);
  wish.current = props;
  const { live, near, dropping, busy, storm, src } = props;
  useEffect(() => wake.current(), [live, near, dropping, busy, storm]);

  useEffect(() => {
    const element = canvas.current;
    const gl = element?.getContext("webgl", { alpha: false, antialias: false, depth: false, powerPreference: "low-power" });
    const brush = gl && prepare(gl);
    if (!element || !gl || !brush) return setPlain(true);
    const still = matchMedia("(prefers-reduced-motion: reduce)");
    const now = { time: 20, pan: 0, force: 0, busy: 0, zap: 0, storm: wish.current.storm ? 1 : 0, spot: [...RESTS] as [number, number] };
    const bolts = Array.from({ length: BOLTS }, () => ({ x: 0, y: 0, age: -1 }));
    let aim = 0, frame = 0, last = 0, empty = 1;

    const draw = () => {
      const { width, height } = element;
      const a = width / height;
      gl.viewport(0, 0, width, height);
      gl.uniform2f(brush.size!, width, height);
      gl.uniform2f(brush.spot!, now.spot[0] * a, now.spot[1]);
      gl.uniform2f(brush.door!, 0.12 * a, 0.08);
      for (const key of ["time", "pan", "force", "busy", "zap", "storm"] as const) gl.uniform1f(brush[key]!, now[key]);
      gl.uniform1f(brush.empty!, empty);
      gl.uniform1f(brush.wide!, PICTURE);
      gl.uniform3fv(brush.bolts!, bolts.flatMap((b) => [b.x * a, b.y, b.age]));
      gl.drawArrays(gl.TRIANGLES, 0, 3);
    };
    const step = (seconds: number) => {
      const w = wish.current;
      const to = (from: number, goal: number, speed: number) => from + (goal - from) * (1 - Math.exp(-seconds * speed));
      now.time += seconds;
      now.pan = to(now.pan, aim * 0.7 + Math.sin(now.time * 0.05) * 0.3, 1.6);
      now.force = to(now.force, w.dropping ? 1.7 : w.near ? 1.2 : 0.65, 2.6);
      now.busy = to(now.busy, w.busy ? 1 : 0, 2);
      now.zap = to(now.zap, 0, 2.2);
      const [x, y] = w.dropping ? DROPS : RESTS;
      now.spot = [to(now.spot[0], x, 4), to(now.spot[1], y, 4)];
      now.storm = w.storm ? Math.min(1, now.storm + seconds / 2.2) : Math.max(0, now.storm - seconds / 1.4);
      for (const bolt of bolts) if (bolt.age >= 0) bolt.age = bolt.age > 1.6 ? -1 : bolt.age + seconds;
    };
    const tick = (at: number) => {
      frame = 0;
      const w = wish.current;
      const rolling = now.storm > 0 && now.storm < 1;
      const awake = !document.hidden && (rolling || w.dropping || (w.live && document.hasFocus()));
      if (still.matches) {
        now.storm = w.storm ? 1 : 0;
        now.force = 0.65;
        return draw();
      }
      if (at - last >= FRAME - 2) {
        step(Math.min(0.1, (at - last) / 1000));
        last = at;
        draw();
      }
      if (awake) frame = requestAnimationFrame(tick);
    };
    const start = () => void (frame ||= requestAnimationFrame(tick));
    wake.current = start;

    const fit = new ResizeObserver(() => {
      element.width = Math.max(1, element.clientWidth);
      element.height = Math.max(1, element.clientHeight);
      draw();
    });
    fit.observe(element);
    show.current = (image) => {
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGB, gl.RGB, gl.UNSIGNED_BYTE, image ?? new ImageData(1, 1));
      empty = image ? 0 : 1;
      start();
    };
    show.current(null);

    const move = (e: PointerEvent) => void (aim = (e.clientX / innerWidth) * 2 - 1);
    const bolt = (e: PointerEvent) => {
      if (e.button !== 0 || !wish.current.live) return;
      const [x, y] = [e.clientX / innerWidth, 1 - e.clientY / innerHeight];
      bolts.unshift(bolts.pop()!);
      Object.assign(bolts[0]!, { x, y, age: 0 });
      const a = innerWidth / innerHeight;
      if (Math.hypot((x - now.spot[0]) * a, y - now.spot[1]) < 0.2) now.zap = 1;
      start();
    };
    const lost = () => setPlain(true);
    addEventListener("pointermove", move, { passive: true });
    addEventListener("focus", start);
    document.addEventListener("visibilitychange", start);
    element.addEventListener("pointerdown", bolt);
    element.addEventListener("webglcontextlost", lost);
    return () => {
      cancelAnimationFrame(frame);
      fit.disconnect();
      wake.current = () => {};
      removeEventListener("pointermove", move);
      removeEventListener("focus", start);
      document.removeEventListener("visibilitychange", start);
      element.removeEventListener("pointerdown", bolt);
      element.removeEventListener("webglcontextlost", lost);
    };
  }, []);

  useEffect(() => {
    if (!src) {
      // The picture comes a moment after the window; without one there is only fog.
      const timer = setTimeout(() => setReady(true), 700);
      return () => clearTimeout(timer);
    }
    const image = new Image();
    image.onload = () => {
      show.current(image);
      setReady(true);
    };
    image.src = src;
    return () => void (image.onload = null);
  }, [src]);

  return (
    <div className="zone" data-dim={props.dim || undefined} data-ready={ready || plain || undefined} aria-hidden="true">
      {plain ? src && <img src={src} alt="" /> : <canvas ref={canvas} />}
    </div>
  );
}

function prepare(gl: WebGLRenderingContext) {
  const program = gl.createProgram()!;
  for (const [kind, code] of [[gl.VERTEX_SHADER, CORNERS], [gl.FRAGMENT_SHADER, PAINT]] as const) {
    const shader = gl.createShader(kind)!;
    gl.shaderSource(shader, code);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) return null;
  gl.useProgram(program);
  // One triangle that covers the window.
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  gl.enableVertexAttribArray(0);
  gl.vertexAttribPointer(gl.getAttribLocation(program, "at"), 2, gl.FLOAT, false, 0, 0);
  gl.bindTexture(gl.TEXTURE_2D, gl.createTexture());
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, true);
  for (const [key, value] of [[gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE], [gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR]] as const) gl.texParameteri(gl.TEXTURE_2D, key, value);
  const names = ["size", "spot", "door", "time", "wide", "pan", "force", "busy", "zap", "storm", "empty", "bolts"] as const;
  return Object.fromEntries(names.map((n) => [n, gl.getUniformLocation(program, n)])) as Record<(typeof names)[number], WebGLUniformLocation | null>;
}
