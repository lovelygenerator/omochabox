// 台本の実行は Worker で行う。終わらない台本を書いても、ページは止まらない(ページの側で打ち切る)。
import { instantiate } from "./log.js";

const engine = fetch("wasm/log.wasm")
  .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`log.wasm: ${r.status}`))))
  .then((bytes) => WebAssembly.compile(bytes))
  .then((module) => instantiate(module));

onmessage = async ({ data: { id, call, args } }) => {
  try {
    const ready = await engine;
    postMessage({ id, started: true });
    postMessage({ id, ...ready[call](...args) });
  } catch (e) {
    postMessage({ id, ok: false, text: String(e.message ?? e), dead: true });
  }
};
