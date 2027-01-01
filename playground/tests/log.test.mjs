// 書き出した dist/ のログの wasm が、見本の台本の期待ログ(*.expected.txt)と同じログを返すことを確かめる。
//   node --test playground/tests/log.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { instantiate } from "../src/log.js";
import { decode, encode } from "../src/share.js";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const dist = join(here, "../dist");
const games = JSON.parse(readFileSync(join(dist, "games.json"), "utf8"));
const module = new WebAssembly.Module(readFileSync(join(dist, "wasm/log.wasm")));

for (const g of games) {
  test(`${g.id}: 台本のログが期待ログと一致する`, async () => {
    const engine = await instantiate(module);
    const scenarios = JSON.parse(readFileSync(join(dist, "games", `${g.id}.json`), "utf8"));
    assert.ok(scenarios.length > 0);
    for (const s of scenarios) {
      const expected = readFileSync(join(root, g.dir, "scenarios", s.name.replace(/\.scn$/, ".expected.txt")), "utf8");
      const { ok, text } = engine.run(s.entry, "", "", s.source);
      assert.ok(ok, `${s.name}: ${text}`);
      assert.equal(text.trimEnd(), expected.trimEnd(), s.name);
      assert.equal(JSON.parse(engine.describe(s.entry).text).name, s.entry);
    }
  });
}

test("台本の誤りは失敗として返り、その後も続けて使える", async () => {
  const engine = await instantiate(module);
  const bad = engine.run("frog", "", "", "start 1\njump\n");
  assert.equal(bad.ok, false);
  assert.match(bad.text, /2/);
  assert.equal(bad.dead, false);
  assert.ok(engine.run("frog", "", "", "start 1\n").ok);
});

test("共有リンクは元に戻り、壊れたものは無視する", async () => {
  const state = { game: "errand", entry: "battle", script: "# 日本語\nattack\n".repeat(200) };
  const hash = await encode(state);
  assert.ok(hash.length < 300);
  assert.deepEqual(await decode(`#${hash}`), state);
  for (const broken of ["", "#s=", "#s=abc", `#${hash.slice(0, -9)}`, "#other"]) assert.equal(await decode(broken), null);
});
