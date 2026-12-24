// Groups the microphone into 100 ms chunks of 16-bit PCM (`sampleRate` is the AudioContext's).
registerProcessor('pcm', class extends AudioWorkletProcessor {
  constructor() { super(); this.chunk = new Int16Array(sampleRate / 10); this.size = 0 }
  process([input]) {
    for (const sample of input[0] ?? []) {
      this.chunk[this.size++] = Math.max(-1, Math.min(1, sample)) * 32767
      if (this.size === this.chunk.length) { this.port.postMessage(this.chunk.slice().buffer); this.size = 0 }
    }
    return true
  }
})
