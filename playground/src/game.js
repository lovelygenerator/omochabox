// iframe の中で画面の wasm を1つ動かす。台本は親のページが `frameElement.scenario` に置く(なければ自分で遊ぶ)。
// yomi で書き換えたルールで動かす画面(`<ゲーム>-rules`)には、ルールも `frameElement.rules` で渡す。
"use strict";
{
  const frame = window.frameElement;
  const files = { "scenario.scn": frame?.scenario ?? null, "rules.yomi": frame?.rules ?? null, lang: frame?.lang ?? null };
  const t = (ja, en) => (frame?.lang === "en" ? en : ja);
  let reason = "";
  const game = new URLSearchParams(location.search).get("game");
  const tell = (type, text) => parent.postMessage({ type, text }, location.origin);

  // 画面が読むファイルには、サーバへ取りに行かずに親の持つ中身を返す
  miniquad_add_plugin({
    name: "playground_files",
    version: "1",
    register_plugin(imports) {
      imports.env.fs_load_file = (ptr, len) => {
        const id = FS.unique_id++;
        const text = files[UTF8ToString(ptr, len)] ?? null;
        FS.loaded_files[id] = text === null ? null : new TextEncoder().encode(text);
        setTimeout(() => wasm_exports.file_loaded(id));
        return id;
      };
      // 画面の `tell_line` は、再生している台本の行番号をログ(info!)に出す
      imports.env.console_info = (ptr) => {
        const text = UTF8ToString(ptr);
        const line = text.match(/scenario line (\d+)$/);
        if (line) tell("line", Number(line[1]));
        else console.info(text);
      };
      // 書き換えたルールの誤り(`playground/rules` の画面が、止まる前に出す)
      imports.env.console_error = (ptr) => {
        const text = UTF8ToString(ptr);
        reason = text.match(/stopped: ([^]*)$/)?.[1] ?? reason;
        console.error(text);
      };
    },
  });

  addEventListener("error", (e) => {
    if (e.error instanceof WebAssembly.RuntimeError) tell("crashed", reason || String(e.error.message));
  });
  // 読み込みの失敗(wasm が取れないなど)は、Macroquad の側で console.error になるだけなので、ここで先に確かめる
  const url = `wasm/${game}.wasm`;
  if (!/^[a-z]+(-rules)?$/.test(game ?? "")) tell("crashed", t("ゲームの名前が違います", "there is no such game"));
  else if (!document.createElement("canvas").getContext("webgl")) tell("crashed", t("このブラウザでは WebGL が使えません", "WebGL is not available in this browser"));
  else load(url);

  const canvas = document.getElementById("glcanvas");
  const ready = setInterval(() => {
    if (!wasm_exports) return;
    clearInterval(ready);
    canvas.focus();
    tell("ready", "");
  }, 50);
}
