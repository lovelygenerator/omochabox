// 書き出した dist/ を Chromium で開き、12本の画面が起動して台本を再生できること・ログと共有リンクが働くことを確かめる。
// Playwright が要る(リポジトリの依存には入れない)。SHOTS=<ディレクトリ> を付けると画面を保存する。
//   npm install --no-save playwright && npx playwright install chromium
//   node --test playground/tests/browser.test.mjs
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { createRequire } from "node:module";
import { dirname, join } from "node:path";
import { after, before, test } from "node:test";
import { fileURLToPath } from "node:url";
import { serve } from "../serve.mjs";

const { chromium } = createRequire(import.meta.url)("playwright");
const dist = join(dirname(fileURLToPath(import.meta.url)), "../dist");
const games = JSON.parse(readFileSync(join(dist, "games.json"), "utf8"));
const shots = process.env.SHOTS;

let server, browser, base;
before(async () => {
  server = await serve(0);
  base = `http://127.0.0.1:${server.address().port}/`;
  browser = await chromium.launch({ args: ["--use-angle=swiftshader", "--enable-unsafe-swiftshader"] });
});
after(async () => {
  await browser?.close();
  server?.close();
});

// ページの言葉はブラウザに合わせて決まるので、英語の検査のほかは日本語のブラウザで開く
const newPage = async (locale = "ja-JP") => {
  const page = await browser.newPage({ locale, viewport: { width: 1400, height: 1000 } });
  page.setDefaultTimeout(20_000);
  return page;
};
const mode = (page, text) => page.waitForFunction((t) => document.getElementById("mode").textContent === t, text);
const logged = (page, text) => page.waitForFunction((t) => document.getElementById("log").textContent.includes(t), text);

test("12本とも起動し、画面のある台本をすべて再生できる", { concurrency: 4 }, async (t) => {
  await Promise.all(
    games.filter((g) => g.screen).map((g) =>
      t.test(g.id, async () => {
        const page = await newPage();
        await page.goto(base);
        await page.selectOption("#game", g.id);
        await mode(page, "自分で遊んでいます");
        await page.waitForTimeout(500);
        if (shots) await page.screenshot({ path: join(shots, `${g.id}-play.png`) });
        const scenarios = JSON.parse(readFileSync(join(dist, "games", `${g.id}.json`), "utf8"));
        for (const s of scenarios.filter((s) => s.entry === g.id)) {
          await page.selectOption("#scenario", s.name);
          await page.click("#replay:enabled");
          await mode(page, "台本の再生画面です");
          await page.waitForTimeout(s.name === g.first ? 1500 : 200);
          if (s.name === g.first) await page.waitForSelector("#line:visible");
          assert.equal(await page.isVisible("#play-error"), false, `${s.name}: ${await page.textContent("#play-error")}`);
          if (shots && s.name === g.first) await page.screenshot({ path: join(shots, `${g.id}-replay.png`) });
        }
        await page.close();
      }),
    ),
  );
});

test("台本を書き換えるとログが変わり、誤りは行番号つきで出て、再生は押せなくなる", async () => {
  const page = await newPage();
  await page.goto(base);
  await logged(page, "start");
  await page.fill("#script", "start 7\nshow\n");
  await logged(page, "シード 7");
  await page.fill("#script", "start 7\njump\n");
  await page.waitForFunction(() => document.getElementById("log").classList.contains("error"));
  assert.match(await page.textContent("#log"), /2/);
  assert.equal(await page.isDisabled("#replay"), true);
  await page.fill("#script", "start 8\n");
  await logged(page, "シード 8");
  assert.equal(await page.isDisabled("#replay"), false);
  await page.close();
});

test("再生している行に印が付いて追いかけ、台本を書き換えると消える", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.selectOption("#game", "delve");
  await logged(page, "start 2977");
  await page.click("#replay:enabled");
  await page.waitForSelector("#line:visible");
  // 欄の高さを超えて進んでも、印は見える所にある
  await page.waitForFunction(() => document.getElementById("script").scrollTop > 0);
  const inside = await page.evaluate(() => {
    const [line, text] = ["line", "script"].map((id) => document.getElementById(id).getBoundingClientRect());
    return line.height > 0 && line.top >= text.top && line.bottom <= text.bottom;
  });
  assert.equal(inside, true);
  if (shots) await page.screenshot({ path: join(shots, "line.png") });
  await page.fill("#script", "start 7\nshow\n");
  await page.waitForSelector("#line", { state: "hidden" });
  await page.close();
});

test("読み込みの途中で同じゲームを選び直しても、ログが出て再生できる", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.waitForFunction(() => document.getElementById("game").options.length > 0);
  for (let i = 0; i < 10; i++) {
    await page.evaluate(() => document.getElementById("game").dispatchEvent(new Event("change")));
    await page.waitForTimeout(20);
  }
  await page.waitForSelector("#replay:enabled");
  await logged(page, "start");
  await page.close();
});

test("共有リンクを開くと、同じゲームと台本になる", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.selectOption("#game", "errand");
  await logged(page, "start");
  await page.selectOption("#scenario", "battle/basic.scn");
  await page.waitForFunction(() => document.getElementById("pane-commands").textContent.includes("attack"));
  await page.waitForFunction(() => document.getElementById("status").textContent === "");
  // 戦闘だけのルール集合には画面がない
  assert.equal(await page.isDisabled("#replay"), true);
  await page.fill("#script", `${await page.inputValue("#script")}\n# 共有の印`);
  await page.click("#share");
  await page.waitForFunction(() => location.hash.startsWith("#s="));
  const [url, script, log] = [page.url(), await page.inputValue("#script"), await page.textContent("#log")];
  const other = await newPage();
  await other.goto(url);
  await other.waitForFunction((l) => document.getElementById("log").textContent === l, log);
  assert.equal(await other.inputValue("#game"), "errand");
  assert.equal(await other.inputValue("#script"), script);
  await Promise.all([page.close(), other.close()]);
});

/** ルールの欄の `from` を `to` に書き換える。 */
const editRules = async (page, from, to) => {
  const rules = await page.inputValue("#rules");
  assert.ok(rules.includes(from), from);
  await page.fill("#rules", rules.replace(from, to));
};

test("ルールを書き換えると、ログと画面がそのルールで動き、共有できて、元に戻せる", async () => {
  const page = await newPage();
  const loaded = [];
  page.on("request", (r) => loaded.push(r.url().split("/").pop()));
  await page.goto(base);
  await mode(page, "自分で遊んでいます");
  await page.fill("#script", "start 1\nstep 200\nshow\n");
  await logged(page, "残機2");
  // 大きい wasm は、書き換えるまで読み込まない
  assert.equal(loaded.some((f) => f.includes("rules.wasm")), false);

  await page.click("#tab-rules");
  await editRules(page, "const LIVES: int = 3", "const LIVES: int = 8");
  await logged(page, "残機7");
  assert.match(await page.textContent("#mode"), /ボタンを押すと画面に入ります/);
  await page.click("#replay:enabled");
  await mode(page, "台本の再生画面です(書き換えたルール)");
  await page.waitForTimeout(1500);
  assert.equal(await page.isVisible("#play-error"), false);
  if (shots) await page.screenshot({ path: join(shots, "rules.png") });

  await page.click("#share");
  await page.waitForFunction(() => location.hash.startsWith("#s="));
  const other = await newPage();
  await other.goto(page.url());
  await logged(other, "残機7");
  await mode(other, "自分で遊んでいます(書き換えたルール)");
  await other.close();

  // 別のゲームを見て戻っても、書き換えは残る
  await page.selectOption("#game", "duel");
  await page.waitForSelector("#tab-rules", { state: "hidden" });
  assert.equal(await page.isVisible("#pane-script"), true);
  await page.selectOption("#game", "frog");
  await page.waitForSelector("#rules-edited", { state: "visible" });
  await page.click("#tab-rules");
  page.once("dialog", (d) => d.accept());
  await page.click("#reset");
  await page.waitForSelector("#rules-edited", { state: "hidden" });
  await page.click("#tab-script");
  await page.fill("#script", "start 1\nstep 200\nshow\n");
  await logged(page, "残機2");
  await page.close();
});

test("ルールの誤りは、行の印と理由が出る。画面で遊んでいる途中の誤りも理由が出る", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.waitForSelector("#replay:enabled");
  await page.click("#tab-rules");
  await editRules(page, "const LIVES: int = 3", "const LIVES int = 3");
  await logged(page, "ルール:10:");
  await page.click("#tab-script");
  await page.click("#wrong");
  await page.waitForSelector("#rules-line:visible");
  assert.equal(await page.isDisabled("#replay"), true);
  if (shots) await page.screenshot({ path: join(shots, "rules-error.png") });
  // コンパイルできないルールで画面を作り直しても、理由が出る
  await page.click("#restart");
  await page.waitForSelector("#play-error:visible");
  assert.match(await page.textContent("#play-error"), /ルール:10:/);

  await editRules(page, "const LIVES int = 3", "const LIVES: int = 3");
  await page.waitForSelector("#rules-edited", { state: "hidden" });
  await editRules(page, "    n.frog = to\n", "    n.frog = to\n    n.frog.x = 40\n");
  await page.click("#tab-script");
  await page.fill("#script", "start 1\n");
  await page.waitForSelector("#replay:enabled");
  await page.click("#restart");
  await mode(page, "自分で遊んでいます(書き換えたルール)");
  const canvas = page.frameLocator("#stage iframe").locator("canvas");
  await canvas.press("Enter", { delay: 100 });
  await canvas.press("ArrowUp", { delay: 100 });
  await page.waitForSelector("#play-error:visible");
  assert.match(await page.textContent("#play-error"), /fn hop で止まりました.*かえるの x が 40/);
  await page.close();
});

test("爆弾には画面がなく、台本とルールを書き換えてログを読める", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.selectOption("#game", "bomb");
  await logged(page, "ドカン!");
  assert.equal(await page.isVisible("#no-screen"), true);
  assert.equal(await page.isVisible("#replay"), false);
  await page.click("#tab-rules");
  await editRules(page, "[game::Event::Lit(fuse)]", "[game::Event::Lit(fuse + 90)]");
  await logged(page, "火がついた(あと9");
  if (shots) await page.screenshot({ path: join(shots, "bomb.png") });
  await page.close();
});

test("「新しく作る」で、宣言したコマンドが台本で動き、書きかけが残り、共有できる", async () => {
  const page = await newPage();
  await page.goto(base);
  await page.selectOption("#game", "new");
  await logged(page, "■ 終了: clear");
  assert.equal(await page.isVisible("#rules"), true);
  await page.selectOption("#scenario", { label: "さいころ(乱数と、選ぶ引数)" });
  await logged(page, "■ 終了: win");
  if (shots) await page.screenshot({ path: join(shots, "new.png") });

  // コマンドと出来事を足す
  await editRules(page, "command play(", 'command cheat(points: int) {\n    s.score += points\n    emit Cheated(points)\n}\n\ncommand play(');
  await logged(page, "'Cheated'");
  await page.click("#wrong");
  await page.waitForSelector("#rules-line:visible");
  await editRules(page, "event {\n", 'event {\n    Cheated(points: int) "ずるをした(${points})"\n');
  await page.waitForSelector("#rules-line", { state: "hidden" });
  await page.click("#tab-script");
  await page.fill("#script", "cheat 30\n");
  await logged(page, "ずるをした(30)");
  await page.click("#tab-commands");
  assert.match(await page.textContent("#pane-commands"), /cheat <points>.*points: int/);
  await page.click("#tab-core");
  assert.match(await page.textContent("#core"), /pub fn cheat\(s: &mut State/);
  if (shots) await page.screenshot({ path: join(shots, "new-core.png") });

  // 開き直しても残る
  await page.reload();
  await page.waitForFunction(() => document.getElementById("game").options.length > 0);
  await page.selectOption("#game", "new");
  await logged(page, "ずるをした(30)");
  assert.equal(await page.inputValue("#scenario"), "");

  // 共有リンクは、書きかけのないブラウザでも同じになる
  await page.click("#share");
  await page.waitForFunction(() => location.hash.startsWith("#s="));
  const context = await browser.newContext({ locale: "ja-JP" });
  const other = await context.newPage();
  await other.goto(page.url());
  await logged(other, "ずるをした(30)");
  assert.equal(await other.inputValue("#rules"), await page.inputValue("#rules"));
  await context.close();

  // ひな形を選び直しても、前の書きかけに戻せる
  await page.selectOption("#scenario", { label: "爆弾(毎ステップのルール)" });
  await logged(page, "ドカン!");
  await page.selectOption("#scenario", "before");
  await logged(page, "ずるをした(30)");

  // ほかのゲームに移ると、見本の欄に戻る
  await page.selectOption("#game", "duel");
  await mode(page, "自分で遊んでいます");
  assert.equal(await page.isVisible("#tab-core"), false);
  assert.equal(await page.isVisible("#tab-rules"), false);
  assert.equal(await page.isVisible("#script"), true);
  await page.close();
});

test("「新しく作る」は、ボタンで操作すると台本が伸びて状態が変わり、戻せる", async () => {
  const page = await newPage();
  const state = (text) => page.waitForFunction((t) => document.getElementById("state").textContent.includes(t), text);
  const press = (name) => page.click(`#make button:text-is("${name}")`);
  await page.goto(base);
  await page.selectOption("#game", "new");
  await state("数: 3\n■ 終了: clear");
  await page.selectOption("#scenario", { label: "さいころ(乱数と、選ぶ引数)" });
  await state("■ 終了: win");
  assert.equal(await page.isVisible("#step-one"), false);
  await press("最初から");
  await state("0 手目");
  await page.fill("#moves input", "7");
  await press("実行");
  for (let i = 1; i <= 3; i++) {
    await press("roll");
    await state(`${i} 手目`);
  }
  await press("hold");
  await state("得点 [#######.............] 7 / 20");
  assert.equal(await page.inputValue("#script"), "start 7\nplay roll\nplay roll\nplay roll\nplay hold\n");
  if (shots) await page.screenshot({ path: join(shots, "new-play.png") });
  await press("1つ戻す");
  await state("3 手目  手元 7 点");

  // 2人で遊ぶゲームは、役割をボタンの前で選び、待っている役割が出る
  await page.selectOption("#scenario", { label: "三目並べ(2人で対戦。役割と入力待ち)" });
  await state("■ 終了: draw");
  await press("最初から");
  await state("□ 入力待ち: p1");
  await page.fill("#moves input", "5");
  await press("実行");
  await state("□ 入力待ち: p2");
  await page.selectOption("#moves select", "p2");
  await page.fill("#moves input", "1");
  await press("実行");
  await state("X . .");
  assert.equal(await page.inputValue("#script"), "put p1 5\nput p2 1\n");
  if (shots) await page.screenshot({ path: join(shots, "new-versus.png") });

  await page.selectOption("#scenario", { label: "爆弾(毎ステップのルール)" });
  await state("■ 終了: boom");
  await press("最初から");
  await state("火はついていない");
  await page.fill("#moves input", "3");
  await press("実行");
  for (const left of [2, 1]) {
    await press("1ステップ進める");
    await state(`あと${left}`);
  }
  assert.equal(await page.inputValue("#script"), "light 3\nstep 2\n");
  await press("1つ戻す");
  await state("あと2");
  // 誤りのあるルールの間は押せない
  await editRules(page, "s.fuse = Some(fuse)", "s.fuse = Some(x)");
  await page.waitForSelector("#make[inert]");
  await editRules(page, "s.fuse = Some(x)", "s.fuse = Some(fuse)");
  await page.waitForSelector("#make:not([inert])");

  // 空白のある文字列も、台本の引数になる
  await editRules(page, "step burn {", 'command say(words: str) {\n    s.exploded = words == "a \\"b\\" \\\\"\n}\n\nstep burn {');
  await page.waitForSelector("#moves form:nth-of-type(2)");
  await page.fill("#moves form:nth-of-type(2) input", 'a "b" \\');
  await page.click("#moves form:nth-of-type(2) button");
  await state("■ 終了: boom");
  await page.close();
});

test("画面が止まると、ページに知らせが届く", async () => {
  const page = await newPage();
  await page.goto(base);
  await mode(page, "自分で遊んでいます");
  // 画面に読めない台本を直接渡して、わざと止める(ページからは、ログが通った台本しか渡らない)
  await page.evaluate(() => {
    const frame = document.querySelector("#stage iframe");
    frame.scenario = "jump";
    frame.contentWindow.location.reload();
  });
  await page.waitForSelector("#play-error:visible");
  await page.click("#restart");
  await mode(page, "自分で遊んでいます");
  assert.equal(await page.isVisible("#play-error"), false);
  await page.close();
});

test("ページの言葉はブラウザに合わせて始まり、切り替えると残り、遊んでいる画面と書きかけは変わらない", async () => {
  const page = await newPage("en-US");
  const japanese = /[ぁ-んァ-ヶ一-龠]/;
  const wait = (text) => page.waitForFunction((t) => document.getElementById("log").textContent.includes(t), text);
  await page.goto(base);
  await mode(page, "You are playing");
  await logged(page, "start");
  for (const tab of ["rules", "commands", "script"]) {
    await page.click(`#tab-${tab}`);
    if (tab !== "script") assert.doesNotMatch(await page.innerText(`#pane-${tab}`), japanese, tab);
  }
  assert.equal(await page.innerText("#lang"), "日本語");
  for (const id of ["play", "edit"]) assert.doesNotMatch(await page.innerText(`#${id}`), japanese, id);
  if (shots) await page.screenshot({ path: join(shots, "english.png") });

  // 英語の誤りでも、行の印が付く
  await page.click("#tab-rules");
  await editRules(page, "const LIVES: int = 3", "const LIVES int = 3");
  await logged(page, "Rules:10:");
  await page.click("#wrong");
  await page.waitForSelector("#rules-line:visible");
  await editRules(page, "const LIVES int = 3", "const LIVES: int = 8");
  await page.waitForSelector("#replay:enabled");

  // 切り替えても、画面は作り直さず、書き換えたルールも残る
  await page.evaluate(() => (document.querySelector("#stage iframe").kept = true));
  await page.click("#lang");
  await page.waitForFunction(() => document.getElementById("mode").textContent.startsWith("自分で遊んでいます"));
  assert.equal(await page.evaluate(() => document.querySelector("#stage iframe").kept), true);
  assert.match(await page.inputValue("#rules"), /const LIVES: int = 8/);
  assert.equal(await page.evaluate(() => document.documentElement.lang), "ja");
  assert.equal(await page.innerText("#tab-script"), "台本");

  // 切り替えは残る。「新しく作る」のひな形も、書き換えていなければ切り替わる
  await page.reload();
  await mode(page, "自分で遊んでいます");
  await page.selectOption("#game", "new");
  await wait("1つ増えた(3)");
  await page.click("#lang");
  await wait("one more (3)");
  assert.doesNotMatch(await page.innerText("#make"), japanese);
  await page.selectOption("#scenario", { label: "Dice (randomness, and arguments to choose from)" });
  await wait("■ finished: win");
  assert.doesNotMatch(await page.innerText("#edit"), japanese);
  if (shots) await page.screenshot({ path: join(shots, "english-new.png") });
  await editRules(page, "const GOAL: int = 20", "const GOAL: int = 21");
  await page.click("#lang");
  await page.waitForFunction(() => document.getElementById("samples-name").textContent === "ひな形");
  assert.match(await page.inputValue("#rules"), /const GOAL: int = 21/);
  await page.close();
});
