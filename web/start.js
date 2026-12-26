// What the graphics card gets to do until the first picture. Some phones take
// the graphics away in that time, and nothing tells why. So the page can say
// how far it came. Only on the screen, nothing is sent.

const MB = 1 << 20;

/// Follows the calls of `all`. `about()` gives lines to read.
export function watched(gl, all) {
  const begun = performance.now(), seconds = () => ((performance.now() - begun) / 1000).toFixed(1);
  const names = gl.getExtension("WEBGL_debug_renderer_info");
  const card = gl.getParameter(names ? names.UNMASKED_RENDERER_WEBGL : gl.RENDERER);
  const formats = [["EXT_texture_compression_bptc", "bc7"], ["WEBGL_compressed_texture_astc", "astc"]].filter(([e]) => gl.getSupportedExtensions()?.includes(e)).map(([, n]) => n);
  const seen = { textures: 0, buffers: 0, programs: 0, draws: 0, longest: 0 };
  let end = gl.isContextLost() ? "at once" : "", last = "";
  const check = (what, from) => {
    const took = performance.now() - from;
    if (took > seen.longest) [seen.longest, last] = [took, what];
    if (!end && gl.isContextLost()) end = `${what}, after ${seconds()} s`;
  };
  const around = (name, each) => {
    const work = all[name];
    all[name] = (...args) => {
      const from = performance.now(), out = work(...args);
      each(args, from);
      return out;
    };
  };
  around("glLinkProgram", () => seen.programs++);
  // The driver translates in the background, so this is where it is waited for.
  around("glGetProgramiv", ([program], from) => check(`program ${program}`, from));
  around("glGetShaderiv", ([shader], from) => check(`shader ${shader}`, from));
  around("glGetError", (_, from) => check(`textures ${(seen.textures / MB).toFixed(0)} MB`, from));
  for (const name of ["glDrawArrays", "glDrawElements"]) around(name, () => seen.draws++);
  around("glBufferData", ([, size]) => (seen.buffers += size));
  around("glCompressedTexImage3D", ([, , , , , , , size]) => (seen.textures += size));
  around("glCompressedTexImage2D", ([, , , , , , size]) => (seen.textures += size));
  around("glTexImage2D", ([, , internal, w, h]) => (seen.textures += w * h * (internal === 0x881a ? 8 : 4)));
  around("glTexImage3D", ([, , , w, h, d]) => (seen.textures += w * h * d * 4));
  return {
    card,
    about: () => [
      `${card ?? "no name"} ${formats.join(" ")}`,
      end ? `lost ${end}` : `fine for ${seconds()} s`,
      `programs ${seen.programs}, draws ${seen.draws}`,
      `textures ${(seen.textures / MB).toFixed(0)} MB, others ${(seen.buffers / MB).toFixed(0)} MB`,
      `longest ${seen.longest.toFixed(0)} ms: ${last}`,
    ],
  };
}
