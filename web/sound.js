// Runs in the sound thread of the browser and empties the ring that
// crates/platform/src/web/audio.rs fills.

class Ring extends AudioWorkletProcessor {
  constructor({ processorOptions: { memory, ring, room } }) {
    super();
    this.counters = new Uint32Array(memory, ring, 2);
    this.frames = new Int16Array(memory, ring + 8, room * 2);
    this.room = room;
    // Sound from before anybody could hear it is left out.
    Atomics.store(this.counters, 1, Atomics.load(this.counters, 0));
  }

  process(_, [[left, right]]) {
    const end = Atomics.load(this.counters, 0);
    let at = this.counters[1];
    for (let i = 0; i < left.length && at !== end; i++) {
      const place = (at % this.room) * 2;
      left[i] = this.frames[place] / 32768;
      if (right) right[i] = this.frames[place + 1] / 32768;
      at = (at + 1) >>> 0;
    }
    Atomics.store(this.counters, 1, at);
    return true;
  }
}

registerProcessor("forger-ring", Ring);
