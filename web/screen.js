// Brings finished pictures to the canvas and leaves WebGL as it was.

const VERTICES = `#version 300 es
out vec2 at;
void main() {
  vec2 p = vec2(gl_VertexID & 1, gl_VertexID >> 1) * 2.0;
  at = vec2(p.x, 1.0 - p.y);
  gl_Position = vec4(p * 2.0 - 1.0, 0.0, 1.0);
}`;
// The game has its colours in the order blue, green, red.
const POINTS = `#version 300 es
precision mediump float;
uniform sampler2D picture;
in vec2 at;
out vec4 color;
void main() { color = vec4(texture(picture, at).bgr, 1.0); }`;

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
    this.array = gl.createVertexArray();
    this.texture = gl.createTexture();
    this.size = [0, 0];
  }

  /// Points of the screen, they come from the page.
  resize(width, height) {
    if (this.canvas.width !== width || this.canvas.height !== height) [this.canvas.width, this.canvas.height] = [width, height];
  }

  show(pixels, w, h) {
    const { gl } = this;
    if (gl.isContextLost()) return;
    const get = (key) => gl.getParameter(key);
    const [program, array, unit, read, draw, view, mask] = [gl.CURRENT_PROGRAM, gl.VERTEX_ARRAY_BINDING, gl.ACTIVE_TEXTURE, gl.READ_FRAMEBUFFER_BINDING, gl.DRAW_FRAMEBUFFER_BINDING, gl.VIEWPORT, gl.COLOR_WRITEMASK].map(get);
    const on = [gl.DEPTH_TEST, gl.BLEND, gl.CULL_FACE, gl.SCISSOR_TEST].filter((c) => gl.isEnabled(c));
    gl.activeTexture(gl.TEXTURE0);
    const bound = get(gl.TEXTURE_BINDING_2D);
    gl.bindTexture(gl.TEXTURE_2D, this.texture);
    if (this.size[0] !== w || this.size[1] !== h) {
      this.size = [w, h];
      gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE);
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE);
    }
    gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels);
    on.forEach((c) => gl.disable(c));
    gl.colorMask(true, true, true, true);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    gl.viewport(0, 0, this.canvas.width, this.canvas.height);
    gl.useProgram(this.program);
    gl.bindVertexArray(this.array);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    gl.bindVertexArray(array);
    gl.useProgram(program);
    gl.bindTexture(gl.TEXTURE_2D, bound);
    gl.activeTexture(unit);
    gl.bindFramebuffer(gl.READ_FRAMEBUFFER, read);
    gl.bindFramebuffer(gl.DRAW_FRAMEBUFFER, draw);
    gl.viewport(...view);
    gl.colorMask(...mask);
    on.forEach((c) => gl.enable(c));
  }
}
