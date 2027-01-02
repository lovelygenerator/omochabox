// 台本の実行は Worker で行う。終わらない台本を書いても、ページは止まらない(ページの側で打ち切る)。
import { instantiate } from "./log.js";

const load = (name) =>
  fetch(`wasm/${name}.wasm`)
    .then((r) => (r.ok ? r.arrayBuffer() : Promise.reject(new Error(`${name}.wasm: ${r.status}`))))
    .then((bytes) => WebAssembly.compile(bytes))
    .then((module) => instantiate(module));

// 見本のログと、yomi で書き換えたルールのログ。大きいので、使うときに初めて読み込む
const engines = {};

onmessage = async ({ data: { id, call, args, lang } }) => {
  try {
    const name = call === "runRules" || call === "runNew" ? "rules" : "log";
    const ready = await (engines[name] ??= load(name));
    ready.setLanguage(lang);
    postMessage({ id, started: true });
    postMessage({ id, ...ready[call](...args) });
  } catch (e) {
    postMessage({ id, ok: false, text: String(e.message ?? e), dead: true });
  }
};
