// Brings what the game plays to the loudspeakers. sound.js is the part of it
// that runs beside the page.

export class Sound {
  /// Browsers allow sound only after a click or a key.
  constructor(memory, { ring, room }) {
    this.context = new AudioContext({ sampleRate: 48000, latencyHint: "interactive" });
    this.ready = this.context.audioWorklet.addModule("sound.js").then(() => {
      const node = new AudioWorkletNode(this.context, "forger-ring", { numberOfInputs: 0, outputChannelCount: [2], processorOptions: { memory: memory.buffer, ring, room } });
      node.connect(this.context.destination);
      this.node = node;
    });
    this.ready.catch((why) => console.log(`forger: no sound: ${why}`));
    const wake = () => this.context.state === "running" || this.context.resume();
    // Phones count a touch only once the finger is lifted.
    for (const what of ["pointerdown", "pointerup", "touchend", "keydown"]) window.addEventListener(what, wake);
    // Nobody wants to hear a game that is out of sight.
    document.addEventListener("visibilitychange", () => (document.hidden ? this.context.suspend() : this.context.resume()));
  }
}
