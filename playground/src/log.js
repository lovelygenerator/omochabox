// ログの wasm(playground/log と playground/rules)を呼ぶ。Worker と Node のテストの両方から使う。

/** wasm を1つ用意する。それぞれの関数は `{ ok, text, dead }` を返す。`dead` なら、その wasm はもう使えない。 */
export async function instantiate(module) {
  const { exports } = await WebAssembly.instantiate(module, {});
  let lang = "ja";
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
      return { ok: false, text: `${lang === "en" ? "the rules stopped" : "ルールの中で止まりました"}: ${read() || e.message}`, dead: true };
    }
  };
  return {
    /** 誤りの文の言葉(`ja` か `en`)。見本の文言は変わらない。 */
    setLanguage: (to) => {
      lang = to;
      exports.set_english(to === "en" ? 1 : 0);
    },
    run: (entry, role, format, source) => call("run", [entry, role, format, source].join("\0")),
    describe: (entry) => call("describe", entry),
    /** yomi のルールで台本を実行する(playground/rules の wasm だけ)。`note` はルールについての知らせ。 */
    runRules: (entry, format, rules, source) => {
      const result = call("run_rules", [entry, format, rules, source].join("\0"));
      if (!result.ok) return result;
      const at = result.text.indexOf("\0");
      return { ...result, note: result.text.slice(0, at), text: result.text.slice(at + 1) };
    },
    /** 「新しく作る」のルールで台本を実行する(playground/rules の wasm だけ)。`info` はルール集合の説明、`core` は変換後の yomi、`state` は今の状態の表示。 */
    runNew: (format, rules, source) => {
      const result = call("run_new_rules", [format, rules, source].join("\0"));
      if (!result.ok) return result;
      const [ok, info, core, state, ...text] = result.text.split("\0");
      return { ...result, ok: ok === "1", info: info && JSON.parse(info), core, state, text: text.join("\0") };
    },
  };
}
