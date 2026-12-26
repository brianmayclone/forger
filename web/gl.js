// The functions of OpenGL that crates/platform/src/gl.rs asks for, on WebGL 2.
// OpenGL has numbers where WebGL has objects, so there is a table.

const RGBA16F = 0x881a, HALF_FLOAT = 0x140b, BGRA = 0x80e1, RGBA = 0x1908, UNSIGNED_BYTE = 0x1401;
const COMPILE_STATUS = 0x8b81, SHADER_TYPE = 0x8b4f;

/// Tries a tiny texture with two layers of 16 bytes.
function takesLayers(gl, format) {
  while (gl.getError()) {}
  const texture = gl.createTexture();
  gl.bindTexture(gl.TEXTURE_2D_ARRAY, texture);
  gl.compressedTexImage3D(gl.TEXTURE_2D_ARRAY, 0, format, 4, 4, 2, 0, new Uint8Array(32));
  gl.deleteTexture(texture);
  return !gl.getError();
}

/// Gives the finished picture to the game. Waiting for the graphics card
/// would cost more time than anything else, so the game gets the picture
/// before this one, which the card has done in the meantime.
class Reader {
  constructor(gl) {
    this.gl = gl;
    this.buffers = [gl.createBuffer(), gl.createBuffer()];
    this.size = "";
    this.turn = 0;
  }

  read(x, y, w, h, out) {
    const { gl } = this, P = gl.PIXEL_PACK_BUFFER;
    const fresh = this.size !== `${w}x${h}`;
    if (fresh) {
      this.size = `${w}x${h}`;
      for (const b of this.buffers) {
        gl.bindBuffer(P, b);
        gl.bufferData(P, w * h * 4, gl.STREAM_READ);
      }
    }
    gl.bindBuffer(P, this.buffers[this.turn]);
    gl.readPixels(x, y, w, h, RGBA, UNSIGNED_BYTE, 0);
    this.turn ^= 1;
    // There is none before the first one.
    if (!fresh) gl.bindBuffer(P, this.buffers[this.turn]);
    gl.getBufferSubData(P, 0, out);
    gl.bindBuffer(P, null);
  }
}

export function graphics(gl, memory, small) {
  const things = [null], places = [];
  const keep = (thing) => things.push(thing) - 1;
  const text = new TextDecoder();
  const bytes = (at, len) => new Uint8Array(memory.buffer, at, len);
  const numbers = (at, n) => new Uint32Array(memory.buffer, at, n);
  const read = (at, len) => text.decode(bytes(at, len).slice());
  const name = (at) => {
    const all = new Uint8Array(memory.buffer);
    return read(at, all.indexOf(0, at) - at);
  };
  const write = (value, at, room) => {
    const b = new TextEncoder().encode(value ?? "").subarray(0, room);
    bytes(at, b.length).set(b);
    return b.length;
  };
  // Framebuffers are bound by their object and asked for by their number.
  const number = new Map();
  const make = (create) => (n, ids) => {
    const out = numbers(ids, n);
    for (let i = 0; i < n; i++) {
      const thing = create();
      number.set(thing, (out[i] = keep(thing)));
    }
  };
  const drop = (remove) => (n, ids) => {
    for (const id of numbers(ids, n)) {
      if (!things[id]) continue;
      remove(things[id]);
      number.delete(things[id]);
      things[id] = null;
    }
  };
  // Everything browsers offer has to be asked for once.
  const offered = new Set(gl.getSupportedExtensions());
  const wanted = ["EXT_color_buffer_float", "EXT_color_buffer_half_float", "OES_texture_float_linear", "EXT_texture_compression_bptc", "EXT_texture_compression_rgtc", "WEBGL_compressed_texture_s3tc", "WEBGL_debug_renderer_info"];
  const has = new Set(wanted.filter((e) => offered.has(e) && gl.getExtension(e)));
  // Firefox offers BC5 and then refuses it for layers.
  for (const [name, format] of [["EXT_texture_compression_bptc", 0x8e8c], ["EXT_texture_compression_rgtc", 0x8dbd]]) {
    if (has.has(name) && !takesLayers(gl, format)) has.delete(name);
  }
  const place = (at) => (at < 0 ? null : places[at]);

  /// A picture in memory for a texture. Null stays null.
  const picture = (at, len) => (at ? bytes(at, len) : null);
  const each = (format) => (format === 0x8227 ? 2 : 4);
  // Empty half float textures come with the kind for bytes.
  const kind = (internal, type) => (internal === RGBA16F && type === UNSIGNED_BYTE ? HALF_FLOAT : type);

  const reader = new Reader(gl);
  // Phones take the materials with half as many points along each edge, a
  // quarter of the memory. The game asks for that size after an error.
  let refused = 0;
  const layers = (work) => (target, level, format, w, ...rest) => {
    if (small && level === 0 && w >= 512) refused = gl.OUT_OF_MEMORY;
    else work(target, level, format, w, ...rest);
  };

  return {
    text(key, out, room) {
      const debug = has.has("WEBGL_debug_renderer_info");
      if (debug && key === gl.VENDOR) key = 0x9245;
      if (debug && key === gl.RENDERER) key = 0x9246;
      return write(gl.getParameter(key), out, room);
    },
    has_extension: (at, len) => +has.has(read(at, len).replace(/^GL_/, "").replace(/^ARB_/, "EXT_")),
    glGetIntegerv(key, out) {
      let value = gl.getParameter(key);
      if (value === null) value = 0;
      if (typeof value === "object") value = number.get(value) ?? value;
      new Int32Array(memory.buffer, out, value.length ?? 1).set(value.length ? value : [Number(value)]);
    },

    glCreateShader: (kind) => keep(gl.createShader(kind)),
    glShaderSource(shader, _n, texts, lens) {
      gl.shaderSource(things[shader], read(numbers(texts, 1)[0], numbers(lens, 1)[0]));
    },
    glCompileShader: (shader) => gl.compileShader(things[shader]),
    glGetShaderiv(shader, key, out) {
      new Int32Array(memory.buffer, out, 1)[0] = Number(gl.getShaderParameter(things[shader], key));
    },
    glGetShaderInfoLog(shader, room, len, out) {
      numbers(len, 1)[0] = write(gl.getShaderInfoLog(things[shader]), out, room);
    },
    glCreateProgram: () => keep(gl.createProgram()),
    glAttachShader: (program, shader) => gl.attachShader(things[program], things[shader]),
    glLinkProgram: (program) => gl.linkProgram(things[program]),
    glGetProgramiv(program, key, out) {
      new Int32Array(memory.buffer, out, 1)[0] = Number(gl.getProgramParameter(things[program], key));
    },
    glGetProgramInfoLog(program, room, len, out) {
      numbers(len, 1)[0] = write(gl.getProgramInfoLog(things[program]), out, room);
    },
    glUseProgram: (program) => gl.useProgram(things[program]),
    glDeleteShader: (shader) => gl.deleteShader(things[shader]),
    glDeleteProgram: (program) => gl.deleteProgram(things[program]),
    glGetUniformLocation(program, at) {
      const found = gl.getUniformLocation(things[program], name(at));
      return found ? places.push(found) - 1 : -1;
    },
    glGetAttribLocation: (program, at) => gl.getAttribLocation(things[program], name(at)),
    glBindAttribLocation: (program, index, at) => gl.bindAttribLocation(things[program], index, name(at)),
    glUniform1i: (at, x) => gl.uniform1i(place(at), x),
    glUniform1f: (at, x) => gl.uniform1f(place(at), x),
    glUniform2f: (at, x, y) => gl.uniform2f(place(at), x, y),
    glUniform3f: (at, x, y, z) => gl.uniform3f(place(at), x, y, z),
    glUniform4f: (at, x, y, z, w) => gl.uniform4f(place(at), x, y, z, w),
    glUniformMatrix4fv(at, n, transpose, value) {
      if (at >= 0) gl.uniformMatrix4fv(places[at], !!transpose, new Float32Array(memory.buffer, value, n * 16));
    },

    glGenBuffers: make(() => gl.createBuffer()),
    glDeleteBuffers: drop((b) => gl.deleteBuffer(b)),
    glBindBuffer: (target, id) => gl.bindBuffer(target, things[id]),
    glBufferData: (target, size, at, usage) => (at ? gl.bufferData(target, bytes(at, size), usage) : gl.bufferData(target, size, usage)),
    glGenVertexArrays: make(() => gl.createVertexArray()),
    glBindVertexArray: (id) => gl.bindVertexArray(things[id]),
    glEnableVertexAttribArray: (i) => gl.enableVertexAttribArray(i),
    glDisableVertexAttribArray: (i) => gl.disableVertexAttribArray(i),
    glVertexAttribPointer: (i, size, kind, normalized, stride, offset) => gl.vertexAttribPointer(i, size, kind, !!normalized, stride, offset),
    glDrawArrays: (mode, first, count) => gl.drawArrays(mode, first, count),
    glDrawElements: (mode, count, kind, offset) => gl.drawElements(mode, count, kind, offset),

    glGenTextures: make(() => gl.createTexture()),
    glDeleteTextures: drop((t) => gl.deleteTexture(t)),
    glBindTexture: (target, id) => gl.bindTexture(target, things[id]),
    glActiveTexture: (unit) => gl.activeTexture(unit),
    glTexParameteri: (target, key, value) => gl.texParameteri(target, key, value),
    glGenerateMipmap: (target) => gl.generateMipmap(target),
    glPixelStorei: (key, value) => gl.pixelStorei(key, value),
    glTexImage2D(target, level, internal, w, h, border, format, type, at) {
      gl.texImage2D(target, level, internal, w, h, border, format, kind(internal, type), picture(at, w * h * 4));
    },
    glTexSubImage2D: (target, level, x, y, w, h, format, type, at) => gl.texSubImage2D(target, level, x, y, w, h, format, type, bytes(at, w * h * 4)),
    glTexImage3D: layers((target, level, internal, w, h, d, border, format, type, at) => gl.texImage3D(target, level, internal, w, h, d, border, format, type, picture(at, w * h * d * each(format)))),
    glTexSubImage3D: (target, level, x, y, z, w, h, d, format, type, at) => gl.texSubImage3D(target, level, x, y, z, w, h, d, format, type, bytes(at, w * h * d * each(format))),
    // WebGL wants the content right away, OpenGL also takes none.
    glCompressedTexImage2D: (target, level, format, w, h, border, size, at) => gl.compressedTexImage2D(target, level, format, w, h, border, at ? bytes(at, size) : new Uint8Array(size)),
    glCompressedTexImage3D: layers((target, level, format, w, h, d, border, size, at) => gl.compressedTexImage3D(target, level, format, w, h, d, border, at ? bytes(at, size) : new Uint8Array(size))),
    glCompressedTexSubImage2D: (target, level, x, y, w, h, format, size, at) => gl.compressedTexSubImage2D(target, level, x, y, w, h, format, bytes(at, size)),
    glCompressedTexSubImage3D: (target, level, x, y, z, w, h, d, format, size, at) => gl.compressedTexSubImage3D(target, level, x, y, z, w, h, d, format, bytes(at, size)),

    glGenFramebuffers: make(() => gl.createFramebuffer()),
    glDeleteFramebuffers: drop((f) => gl.deleteFramebuffer(f)),
    glBindFramebuffer: (target, id) => gl.bindFramebuffer(target, things[id]),
    glFramebufferTexture2D: (target, at, kind, id, level) => gl.framebufferTexture2D(target, at, kind, things[id], level),
    glCheckFramebufferStatus: (target) => gl.checkFramebufferStatus(target),
    glDrawBuffer: (buffer) => gl.drawBuffers([buffer]),
    glReadBuffer: (buffer) => gl.readBuffer(buffer),
    glBlitFramebuffer: (...all) => gl.blitFramebuffer(...all),
    glReadPixels(x, y, w, h, format, type, at) {
      const out = bytes(at, w * h * 4);
      if (format !== BGRA) return gl.readPixels(x, y, w, h, format, type, out);
      reader.read(x, y, w, h, out);
      const points = new Uint32Array(memory.buffer, at, w * h);
      for (let i = 0; i < points.length; i++) {
        const p = points[i];
        points[i] = (p & 0xff00ff00) | ((p & 0xff) << 16) | ((p >>> 16) & 0xff);
      }
    },

    glEnable: (cap) => gl.enable(cap),
    glDisable: (cap) => gl.disable(cap),
    glBlendFunc: (a, b) => gl.blendFunc(a, b),
    glBlendFuncSeparate: (a, b, c, d) => gl.blendFuncSeparate(a, b, c, d),
    glDepthFunc: (f) => gl.depthFunc(f),
    glDepthMask: (on) => gl.depthMask(!!on),
    glCullFace: (mode) => gl.cullFace(mode),
    glFrontFace: (mode) => gl.frontFace(mode),
    glViewport: (x, y, w, h) => gl.viewport(x, y, w, h),
    glClearColor: (r, g, b, a) => gl.clearColor(r, g, b, a),
    glClear: (mask) => gl.clear(mask),
    glColorMask: (r, g, b, a) => gl.colorMask(!!r, !!g, !!b, !!a),
    glGetError() {
      const error = refused || gl.getError();
      refused = 0;
      return error;
    },
    glFlush: () => gl.flush(),
    glFinish: () => gl.finish(),
  };
}
