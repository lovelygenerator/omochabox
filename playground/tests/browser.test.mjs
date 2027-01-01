// 書き出した dist/ を Chromium で開き、8本の画面が起動して台本を再生できること・ログと共有リンクが働くことを確かめる。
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

const newPage = async () => {
  const page = await browser.newPage({ viewport: { width: 1400, height: 1000 } });
  page.setDefaultTimeout(20_000);
  return page;
};
const mode = (page, text) => page.waitForFunction((t) => document.getElementById("mode").textContent === t, text);
const logged = (page, text) => page.waitForFunction((t) => document.getElementById("log").textContent.includes(t), text);

test("8本とも起動し、画面のある台本をすべて再生できる", { concurrency: 4 }, async (t) => {
  await Promise.all(
    games.map((g) =>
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
