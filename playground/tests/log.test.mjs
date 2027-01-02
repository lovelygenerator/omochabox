// 書き出した dist/ のログの wasm が、見本の台本の期待ログ(*.expected.txt)と同じログを返すことを確かめる。
// 書き換えていない yomi のルール(rules.wasm)でも同じになることも確かめる(細かい検査は playground/rules/tests)。
//   node --test playground/tests/log.test.mjs
import assert from "node:assert/strict";
import { existsSync, readFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";
import { instantiate } from "../src/log.js";
import { decode, encode } from "../src/share.js";

const here = dirname(fileURLToPath(import.meta.url));
const root = join(here, "../..");
const dist = join(here, "../dist");
const games = JSON.parse(readFileSync(join(dist, "games.json"), "utf8"));
const [module, rulesModule] = ["log", "rules"].map(
  (name) => new WebAssembly.Module(readFileSync(join(dist, `wasm/${name}.wasm`))),
);
const rulesOf = (id) => readFileSync(join(dist, "rules", `${id}.yomi`), "utf8");

for (const g of games) {
  test(`${g.id}: 台本のログが期待ログと一致する`, async () => {
    const engine = await instantiate(module);
    const rules = g.rules && { engine: await instantiate(rulesModule), source: rulesOf(g.id) };
    const scenarios = JSON.parse(readFileSync(join(dist, "games", `${g.id}.json`), "utf8"));
    assert.ok(scenarios.length > 0);
    for (const s of scenarios) {
      const { ok, text } = engine.run(s.entry, "", "", s.source);
      assert.ok(ok, `${s.name}: ${text}`);
      // 爆弾には期待ログがない
      const expected = join(root, g.dir, "scenarios", s.name.replace(/\.scn$/, ".expected.txt"));
      if (g.screen || existsSync(expected)) assert.equal(text.trimEnd(), readFileSync(expected, "utf8").trimEnd(), s.name);
      if (rules)
        assert.deepEqual(rules.engine.runRules(s.entry, "", rules.source, s.source), { ok: true, text, note: "", dead: false });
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

test("書き換えたルールの誤りは理由が返り、その後も続けて使える", async () => {
  const engine = await instantiate(rulesModule);
  const source = rulesOf("frog");
  const run = (from, to) => {
    assert.ok(source.includes(from));
    return engine.runRules("frog", "", source.replace(from, to), "start 1\nstep 3\nshow\n");
  };
  assert.match(run("const LIVES: int = 3", "const LIVES: int = 7").text, /残機7/);
  assert.match(run("const LIVES: int = 3", "const LIVES int = 3").text, /^ルール:10:\d+: エラー: /);
  const started = performance.now();
  const endless = run("n.time_left -= 1", "while true { n.time_left -= 0 }");
  assert.match(endless.text, /fn clock で止まりました.*上限を超えました（frog::clock の \d+ 行目）/);
  assert.ok(performance.now() - started < 4000, "ページが打ち切る 5 秒より前に理由を返す");
  assert.equal(endless.dead, false);
  assert.match(run('"..##.....##.."', '"..#......##.."').note, /盤の絵/);
});

test("「新しく作る」のひな形は決着まで動き、誤りは理由が返って、その後も続けて使える", async () => {
  const engine = await instantiate(rulesModule);
  const all = JSON.parse(readFileSync(join(dist, "new.json"), "utf8"));
  assert.equal(all.ja.length, all.en.length);
  for (const { name, rules, script } of [...all.ja, ...all.en]) {
    const good = engine.runNew("", rules, script);
    assert.ok(good.ok, `${name}: ${good.text}`);
    assert.match(good.text, /■ finished: /, name);
    assert.ok(good.info.commands.length > 0, name);
    assert.match(good.core, /^pub struct State \{$/m, name);
    const bad = engine.runNew("", rules.replace(/^finish /m, "finis "), script);
    assert.equal(bad.ok || bad.dead, false);
    assert.match(bad.text, /^ルール:\d+:1: エラー: ここに書けるのは/);
  }
});

test("英語にすると、誤りの文だけが英語になる", async () => {
  const engine = await instantiate(rulesModule);
  engine.setLanguage("en");
  const source = rulesOf("frog");
  const run = (from, to) => engine.runRules("frog", "", source.replace(from, to), "start 1\nstep 3\nshow\n").text;
  assert.match(run("const LIVES: int = 3", "const LIVES int = 3"), /^Rules:10:\d+: error: /);
  assert.match(run("n.time_left -= 1", "n.time_left = 1 / 0"), /^the rules stopped in fn clock .*\(in frog::clock, line \d+\)/);
  assert.match(run("const LIVES: int = 3", "const LIVES: int = 7"), /残機7/);
});

test("共有リンクは元に戻り、壊れたものは無視する", async () => {
  const state = { game: "errand", entry: "battle", script: "# 日本語\nattack\n".repeat(200) };
  const hash = await encode(state);
  assert.ok(hash.length < 300);
  assert.deepEqual(await decode(`#${hash}`), state);
  const edited = { ...state, rules: "fn init()" };
  assert.deepEqual(await decode(await encode(edited)), edited);
  assert.equal(await decode(await encode({ ...state, rules: 1 })), null);
  for (const broken of ["", "#s=", "#s=abc", `#${hash.slice(0, -9)}`, "#other"]) assert.equal(await decode(broken), null);
});
