// Brings the finished picture and what lies above it to the canvas, and leaves
// WebGL as it was.

const VERTICES = `#version 300 es
out vec2 at;
void main() {
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
  at = vec2(p.x, 1.0 - p.y);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;
// What lies above has its colours in the order blue, green, red and they are
// weakened by its alpha already.
const POINTS = `#version 300 es
precision mediump float;
uniform sampler2D scene, above;
in vec2 at;
out vec4 color;
void main() {
  vec4 over = texture(above, at).bgra;
  color = vec4(over.rgb + texture(scene, at).rgb * (1.0 - over.a), 1.0);
}`;

export class Screen {
  constructor(gl, canvas) {
    this.gl = gl;
    this.canvas = canvas;
    const program = (this.program = gl.createProgram());
    for (const [kind, text] of [[gl.VERTEX_SHADER, VERTICES], [gl.FRAGMENT_SHADER, POINTS]]) {
      const shader = gl.createShader(kind);
      gl.shaderSource(shader, text);
      gl.compileShader(shader);
      gl.attachShader(program, shader);
    }
    gl.linkProgram(program);
    const before = gl.getParameter(gl.CURRENT_PROGRAM);
    gl.useProgram(program);
    gl.uniform1i(gl.getUniformLocation(program, "above"), 1);
    gl.useProgram(before);
    this.array = gl.createVertexArray();
    /// The texture with the picture of the game.
    this.scene = null;
    this.texture = gl.createTexture();
    this.size = [0, 0];
  }

  /// Points of the screen, they come from the page.
  resize(width, height) {
    if (this.canvas.width !== width || this.canvas.height !== height) [this.canvas.width, this.canvas.height] = [width, height];
  }

  /// `pixels` gives the points of some rows. Of 32 bands those with a bit in
  /// `changed` are new.
  show(pixels, w, h, changed) {
    const { gl } = this;
    if (gl.isContextLost()) return;
    const get = (key) => gl.getParameter(key);
    const [program, array, unit, read, draw, view, mask] = [gl.CURRENT_PROGRAM, gl.VERTEX_ARRAY_BINDING, gl.ACTIVE_TEXTURE, gl.READ_FRAMEBUFFER_BINDING, gl.DRAW_FRAMEBUFFER_BINDING, gl.VIEWPORT, gl.COLOR_WRITEMASK].map(get);
    const on = [gl.DEPTH_TEST, gl.BLEND, gl.CULL_FACE, gl.SCISSOR_TEST].filter((c) => gl.isEnabled(c));
    const bound = [this.scene, this.texture].map((texture, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      const old = get(gl.TEXTURE_BINDING_2D);
      gl.bindTexture(gl.TEXTURE_2D, texture);
      if (texture) {
        for (const key of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_2D, key, gl.LINEAR);
        for (const key of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T]) gl.texParameteri(gl.TEXTURE_2D, key, gl.CLAMP_TO_EDGE);
      }
      return old;
    });
    if (this.size[0] !== w || this.size[1] !== h) {
      this.size = [w, h];
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      changed = -1;
    }
    const band = Math.ceil(h / 32);
    for (let i = 0; i * band < h; i++) {
      if (!((changed >>> i) & 1)) continue;
      const first = i * band;
      while (i < 31 && (changed >>> (i + 1)) & 1) i++;
      const rows = Math.min(h, (i + 1) * band) - first;
      if (rows > 0) gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, first, w, rows, gl.RGBA, gl.UNSIGNED_BYTE, pixels(first, rows));
    }
    on.forEach((c) => gl.disable(c));
    gl.colorMask(true, true, true, true);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.array);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(array);
    gl.useProgram(program);
    bound.forEach((texture, i) => {
      gl.activeTexture(gl.TEXTURE0 + i);
      gl.bindTexture(gl.TEXTURE_2D, texture);
    });
    gl.activeTexture(unit);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, read);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, draw);
    gl.viewport(...view);
    gl.colorMask(...mask);
    on.forEach((c) => gl.enable(c));
  }

  /// What `show` has drawn just now, from top to bottom in the order of the
  /// game. Slow, for tests.
  picture() {
    const { gl } = this, { width, height } = this.canvas;
    const read = gl.getParameter(gl.READ_FRAMEBUFFER_BINDING);
    const all = new Uint8Array(width * height * 4), out = new Uint8Array(all.length);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, null);
    gl.readPixels(0, 0, width, height, gl.RGBA, gl.UNSIGNED_BYTE, all);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, read);
    for (let y = 0; y < height; y++) out.set(all.subarray((height - 1 - y) * width * 4, (height - y) * width * 4), y * width * 4);
    for (let i = 0; i < out.length; i += 4) [out[i], out[i + 2]] = [out[i + 2], out[i]];
    return { pixels: out, width, height };
  }
}
