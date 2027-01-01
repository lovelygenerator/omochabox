// iframe の中で画面の wasm を1つ動かす。台本は親のページが `frameElement.scenario` に置く(なければ自分で遊ぶ)。
"use strict";
{
  const frame = window.frameElement;
  const scenario = frame?.scenario ?? null;
  const game = new URLSearchParams(location.search).get("game");
  const tell = (type, text) => parent.postMessage({ type, text }, location.origin);

  // 画面が読む唯一のファイル scenario.scn には、サーバへ取りに行かずに親の台本を返す
  miniquad_add_plugin({
    name: "playground_scenario",
    version: "1",
    register_plugin(imports) {
      imports.env.fs_load_file = () => {
        const id = FS.unique_id++;
        FS.loaded_files[id] = scenario === null ? null : new TextEncoder().encode(scenario);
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
    },
  });

  addEventListener("error", (e) => {
    if (e.error instanceof WebAssembly.RuntimeError) tell("crashed", String(e.error.message));
  });
  // 読み込みの失敗(wasm が取れないなど)は、Macroquad の側で console.error になるだけなので、ここで先に確かめる
  const url = `wasm/${game}.wasm`;
  if (!/^[a-z]+$/.test(game ?? "")) tell("crashed", "ゲームの名前が違います");
  else if (!document.createElement("canvas").getContext("webgl")) tell("crashed", "このブラウザでは WebGL が使えません");
  else load(url);

  const canvas = document.getElementById("glcanvas");
  const ready = setInterval(() => {
    if (!wasm_exports) return;
    clearInterval(ready);
    canvas.focus();
    tell("ready", "");
  }, 50);
}
