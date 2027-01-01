// ログの wasm(playground/log)を呼ぶ。Worker と Node のテストの両方から使う。

/** wasm を1つ用意する。`run` / `describe` は `{ ok, text, dead }` を返す。`dead` なら、その wasm はもう使えない。 */
export async function instantiate(module) {
  const { exports } = await WebAssembly.instantiate(module, {});
  const read = () =>
    new TextDecoder().decode(new Uint8Array(exports.memory.buffer, exports.output(), exports.output_len()));
  const call = (name, input) => {
    const bytes = new TextEncoder().encode(input);
    const at = exports.input(bytes.length);
    new Uint8Array(exports.memory.buffer, at, bytes.length).set(bytes);
    try {
      const ok = exports[name]() === 1;
      return { ok, text: read(), dead: false };
    } catch (e) {
      // ルールの誤り(panic)。理由はメモリに残っている
      exports.take_panic();
      return { ok: false, text: `ルールの中で止まりました: ${read() || e.message}`, dead: true };
    }
  };
  return {
    run: (entry, role, format, source) => call("run", [entry, role, format, source].join("\0")),
    describe: (entry) => call("describe", entry),
  };
}
