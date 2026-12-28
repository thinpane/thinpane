import fragment from './pane.glsl?raw';

const VERTEX = 'attribute vec2 at; void main() { gl_Position = vec4(at, 0., 1.); }';
/** How long the pane takes to open, in seconds. */
const OPENING = 2.4;

function createProgram(gl: WebGLRenderingContext) {
  const program = gl.createProgram();
  for (const [type, source] of [
    [gl.VERTEX_SHADER, VERTEX],
    [gl.FRAGMENT_SHADER, fragment],
  ] as const) {
    const shader = gl.createShader(type)!;
    gl.shaderSource(shader, source);
    gl.compileShader(shader);
    gl.attachShader(program, shader);
  }
  gl.linkProgram(program);
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    return null;
  }
  gl.useProgram(program);
  // One triangle that covers everything
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
  gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
  const at = gl.getAttribLocation(program, 'at');
  gl.enableVertexAttribArray(at);
  gl.vertexAttribPointer(at, 2, gl.FLOAT, false, 0, 0);
  return {
    size: gl.getUniformLocation(program, 'size'),
    time: gl.getUniformLocation(program, 'time'),
    turn: gl.getUniformLocation(program, 'turn'),
  };
}

const clamp = (value: number, limit: number) => Math.max(-limit, Math.min(limit, value));

/** Draws the pane while it can be seen. Returns false where WebGL doesn't work. */
export function showPane(canvas: HTMLCanvasElement): boolean {
  const gl = canvas.getContext('webgl', {antialias: false, powerPreference: 'low-power'});
  let uniforms = gl && createProgram(gl);
  if (!gl || !uniforms) {
    return false;
  }

  const still = matchMedia('(prefers-reduced-motion: reduce)');
  let time = 0;
  let last = 0;
  let request = 0;
  let visible = false;
  let quality = 1;
  let slowFrames = 0;
  // Where the mouse is, from -1 to 1, and where the pane has got to
  const mouse = {x: 0, y: 0};
  const look = {x: 0, y: 0};
  // How far it was dragged
  const dragged = {x: 0, y: 0};
  let drag: {x: number; y: number} | null = null;

  function draw() {
    if (!gl || !uniforms) {
      return;
    }
    // It starts seen from its edge, as thin as it is, then opens.
    const open = still.matches ? 1 : 1 - (1 - Math.min(time / OPENING, 1)) ** 4;
    const yaw =
      1.52 + (0.5 - 1.52 + 0.17 * Math.sin(time * 0.5)) * open + look.x * 0.22 + dragged.x;
    const pitch = 0.05 * Math.sin(time * 0.37) * open + look.y * 0.14 + dragged.y;
    const [c, s, k, j] = [Math.cos(yaw), Math.sin(yaw), Math.cos(pitch), Math.sin(pitch)];
    gl.uniform2f(uniforms.size, canvas.width, canvas.height);
    // A still picture shows a moment with good colours.
    gl.uniform1f(uniforms.time, still.matches ? 4 : time);
    gl.uniformMatrix3fv(uniforms.turn, false, [c, j * s, -k * s, 0, k, j, s, -j * c, k * c]);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }

  function resize() {
    const size = Math.round(canvas.clientWidth * Math.min(devicePixelRatio * 1.25, 2) * quality);
    if (size > 0 && canvas.width !== size) {
      canvas.width = canvas.height = size;
      gl!.viewport(0, 0, size, size);
    }
    draw();
  }

  function frame(now: number) {
    const elapsed = (now - last) / 1000;
    last = now;
    // Draws fewer pixels where the GPU can't keep up
    slowFrames = elapsed > 0.024 ? slowFrames + 1 : Math.max(0, slowFrames - 1);
    if (slowFrames > 20 && quality > 0.4) {
      quality *= 0.75;
      slowFrames = 0;
      resize();
    }
    const step = Math.min(elapsed, 0.05);
    time += step;
    const follow = 1 - Math.exp(-step * 5);
    look.x += (mouse.x - look.x) * follow;
    look.y += (mouse.y - look.y) * follow;
    if (!drag) {
      const back = Math.exp(-step * 2.2);
      dragged.x *= back;
      dragged.y *= back;
    }
    draw();
    request = requestAnimationFrame(frame);
  }

  function update() {
    cancelAnimationFrame(request);
    if (still.matches) {
      draw();
    } else if (visible && !document.hidden) {
      last = performance.now();
      request = requestAnimationFrame(frame);
    }
  }

  new ResizeObserver(resize).observe(canvas);
  new IntersectionObserver(entries => {
    visible = entries.at(-1)!.isIntersecting;
    update();
  }).observe(canvas);
  document.addEventListener('visibilitychange', update);
  still.addEventListener('change', update);

  addEventListener('pointermove', event => {
    if (still.matches) {
      return;
    }
    if (drag) {
      dragged.x += (event.clientX - drag.x) * 0.008;
      dragged.y = clamp(dragged.y + (event.clientY - drag.y) * 0.005, 0.7);
      drag = {x: event.clientX, y: event.clientY};
    } else if (event.pointerType === 'mouse') {
      const box = canvas.getBoundingClientRect();
      mouse.x = clamp(((event.clientX - box.left - box.width / 2) / innerWidth) * 2, 1);
      mouse.y = clamp((event.clientY - box.top - box.height / 2) / box.height, 1);
    }
  });
  canvas.addEventListener('pointerdown', event => {
    canvas.setPointerCapture(event.pointerId);
    drag = {x: event.clientX, y: event.clientY};
    // Goes back the short way after several turns
    dragged.x %= Math.PI * 2;
  });
  for (const type of ['pointerup', 'pointercancel'] as const) {
    canvas.addEventListener(type, () => {
      drag = null;
    });
  }

  // The system can take the GPU away for a while, as phones do.
  canvas.addEventListener('webglcontextlost', event => {
    event.preventDefault();
    uniforms = null;
  });
  canvas.addEventListener('webglcontextrestored', () => {
    uniforms = createProgram(gl);
    draw();
  });
  return true;
}
