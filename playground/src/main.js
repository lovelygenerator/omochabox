import { language, t, toggle, translate } from "./lang.js";
import { decode, encode } from "./share.js";

const $ = (id) => document.getElementById(id);
const get = (url) => fetch(url).then((r) => (r.ok ? r : Promise.reject(new Error(`${url}: ${r.status}`))));
const json = (url) => get(url).then((r) => r.json());
const text = (url) => get(url).then((r) => r.text());
const option = (value, text) => new Option(text, value);

const SOURCE = "https://github.com/lovelygenerator/omochabox/tree/main/";
/** この時間で終わらない台本は打ち切る。 */
const LIMIT_MS = 5000;
/** 画面に出すログの文字数の上限(長すぎるとブラウザが重くなる)。 */
const LOG_MAX = 300_000;
/** 「新しく作る」。見本と違い、ルールと台本の両方を書く(ひな形は `new.json`)。 */
const NEW = {
  id: "new",
  title: "＋ 新しく作る",
  about: "コマンド・状態・出来事を自分で宣言して、ルールを一から作る。ひな形を選んで書き換える。",
  en: {
    title: "＋ New game",
    about: "Declare your own commands, state and events, and write the rules from scratch. Pick a template and edit it.",
  },
  dir: "playground/new",
  custom: true,
};

/** ゲームの表示名・説明・操作(今の言葉)。 */
const say = (g, key) => t(g[key], g.en[key]);

// --- ログ(Worker)---

let worker = null;
let waiting = null;
let lastId = 0;

/** Worker に1つ頼む。前の頼みが残っていれば、Worker ごと打ち切る。 */
function ask(call, ...args) {
  if (waiting) stop({ ok: false, cancelled: true, text: "" });
  worker ??= new Worker("log-worker.js", { type: "module" });
  const id = ++lastId;
  return new Promise((resolve) => {
    waiting = { resolve, timer: 0 };
    worker.onmessage = ({ data }) => {
      if (data.id !== id) return;
      // wasm の読み込みにかかる時間は数えない
      if (data.started)
        waiting.timer = setTimeout(
          () => stop({ ok: false, text: t(`${LIMIT_MS / 1000} 秒で終わらなかったので打ち切りました`, `stopped, because it did not finish in ${LIMIT_MS / 1000} seconds`) }),
          LIMIT_MS,
        );
      else if (data.dead) stop(data);
      else finish(data);
    };
    worker.onerror = (e) => stop({ ok: false, text: e.message || t("ログの Worker を読み込めませんでした", "cannot load the worker for logs") });
    worker.postMessage({ id, call, args, lang: language() });
  });
}

function finish(result) {
  clearTimeout(waiting.timer);
  const { resolve } = waiting;
  waiting = null;
  resolve(result);
}

function stop(result) {
  worker.terminate();
  worker = null;
  finish(result);
}

// --- 状態 ---

let games = [];
let game = null;
let scenarios = [];
/** 台本を読むルール集合(森のおつかいだけ、全体 `errand` と戦闘 `battle` の2つがある)。 */
let entry = "";
let playable = false;
/** 書き換える前のルール(yomi のソース)。ルールを書き換えられないゲームでは `null`。 */
let original = null;
/** ゲームごとの、書き換えたルール(ゲームを選び直しても残す)。 */
const drafts = new Map();
/** 書き換えたルール。書き換えていなければ `null`(見本のルールをそのまま使う)。 */
const editedRules = () => (original !== null && $("rules").value !== original ? $("rules").value : null);
/** ルールの誤りのある行(1始まり。0 はない)。 */
let wrong = 0;

// --- 画面(iframe)---

let frame = null;
/** 画面が再生している台本の行(1始まり。0 はまだない)。 */
let playing = 0;

/** 画面を作り直す。`scenario` を渡せば台本を再生し、`null` なら自分で遊ぶ。ルールを書き換えていれば、そのルールで動かす。 */
function play(scenario) {
  frame?.remove();
  frame = null;
  const screen = game.screen;
  for (const id of ["stage", "screen-buttons", "controls"]) $(id).hidden = !screen;
  $("no-screen").hidden = screen || game.custom;
  $("make").hidden = !game.custom;
  $("play-error").hidden = true;
  $("mode").textContent = t("読み込み中…", "loading…");
  playing = 0;
  showLine();
  if (!screen) return;
  frame = document.createElement("iframe");
  frame.title = t(`${game.title}の画面`, `Screen of ${game.en.title}`);
  frame.width = game.width;
  frame.height = game.height;
  frame.scenario = scenario;
  frame.rules = editedRules();
  frame.lang = language();
  frame.src = `game.html?game=${game.id}${frame.rules === null ? "" : "-rules"}`;
  $("stage").append(frame);
  fit();
}

/** 画面は決まった大きさで描かれるので、欄の幅に合わせて縮める。 */
function fit() {
  if (!frame) return;
  const width = $("stage").clientWidth;
  const scale = Math.min(1, width / game.width);
  frame.style.left = `${(width - game.width * scale) / 2}px`;
  frame.style.transform = `scale(${scale})`;
  $("stage").style.height = `${game.height * scale}px`;
}
new ResizeObserver(fit).observe($("stage"));

addEventListener("message", (e) => {
  if (e.origin !== location.origin || e.source !== frame?.contentWindow) return;
  if (e.data.type === "ready") {
    frame.ready = true;
    showMode();
  }
  if (e.data.type === "line") {
    playing = e.data.text;
    follow();
  }
  if (e.data.type === "crashed") {
    frame.ready = false;
    $("mode").textContent = "";
    $("play-error").textContent = t(
      `画面が止まりました(${e.data.text})。「自分で遊ぶ」でやり直せます。`,
      `The screen stopped (${e.data.text}). Press “Play it yourself” to start again.`,
    );
    $("play-error").hidden = false;
  }
});

/** 画面が何を動かしているか。ルールを書き換えた後は、動いている画面がまだ前のルールのことも伝える。 */
function showMode() {
  if (!frame?.ready) return;
  const stale = frame.rules !== editedRules();
  $("mode").textContent =
    (frame.scenario === null ? t("自分で遊んでいます", "You are playing") : t("台本の再生画面です", "Playing the script")) +
    (stale
      ? t("(ルールの書き換えは、どちらかのボタンを押すと画面に入ります)", " (press either button to use the edited rules on the screen)")
      : frame.rules === null
        ? ""
        : t("(書き換えたルール)", " (edited rules)"));
}

// --- 行の印 ---

/** 欄 `text` の `n` 行目(1始まり)に、印 `mark` を重ねる。見えない行なら消す。 */
function markLine(mark, text, n) {
  const style = getComputedStyle(text);
  const height = parseFloat(style.lineHeight);
  const top = text.clientTop + parseFloat(style.paddingTop) + (n - 1) * height - text.scrollTop;
  mark.hidden = !(n > 0 && top > -height && top < text.clientHeight);
  mark.style.top = `${top}px`;
  mark.style.height = `${height}px`;
}

/** 再生している行に印を付ける。欄の中身が再生中の台本と違えば(書き換えた・別の見本を選んだ)、印を消す。 */
function showLine() {
  markLine($("line"), $("script"), frame?.scenario === $("script").value ? playing : 0);
}

/** ルールの誤りのある行に印を付ける。 */
function showWrong() {
  markLine($("rules-line"), $("rules"), wrong);
  $("wrong").hidden = wrong === 0;
}
$("rules").addEventListener("scroll", showWrong);
new ResizeObserver(showWrong).observe($("rules"));

/** 再生している行が欄の外に出たら、見える所までスクロールする。欄を触っている間は動かさない。 */
function follow() {
  const text = $("script");
  const height = parseFloat(getComputedStyle(text).lineHeight);
  const y = (playing - 1) * height;
  const seen = y >= text.scrollTop && y + 2 * height <= text.scrollTop + text.clientHeight;
  if (!seen && frame.scenario === text.value && document.activeElement !== text) text.scrollTop = y - text.clientHeight / 3;
  showLine();
}
$("script").addEventListener("scroll", showLine);
new ResizeObserver(showLine).observe($("script"));

// --- 台本とログ ---

let timer = 0;
function edited() {
  clearTimeout(timer);
  $("replay").disabled = true;
  showLine();
  timer = setTimeout(run, 300);
}

/** ルールの欄が変わった。 */
function rulesChanged() {
  const rules = editedRules();
  if (rules === null) drafts.delete(game.id);
  else drafts.set(game.id, rules);
  $("rules-edited").hidden = $("reset").disabled = rules === null;
  wrong = 0;
  showWrong();
  showMode();
}

// --- 「新しく作る」の書きかけ(このブラウザに残す)---

/** 書きかけ。`before` は、ひな形や共有リンクで置き換わる前のもの。 */
const stored = (key) => {
  try {
    const it = JSON.parse(localStorage.getItem(`omochabox-${key}`));
    return typeof it?.rules === "string" && typeof it.script === "string" ? it : null;
  } catch {
    return null;
  }
};
const store = (key, { rules, script }) => {
  try {
    localStorage.setItem(`omochabox-${key}`, JSON.stringify({ rules, script }));
  } catch {
    // 保存できない設定のブラウザでも、書くことはできる
  }
};
const same = (a, b) => a?.rules === b?.rules && a?.script === b?.script;
const current = () => ({ rules: $("rules").value, script: $("script").value });

/** 「新しく作る」のひな形(言葉ごと。並びは同じ)。 */
let templates = {};

/** 置き換わる中身を残す。ルールがひな形のままなら、前に残したものを消さないように残さない。 */
function keep(draft) {
  if (draft && !Object.values(templates).flat().some((it) => it.rules === draft.rules)) store("before", draft);
}

/** 「新しく作る」の欄の中身を入れ替える。 */
function fill({ rules, script }) {
  $("rules").value = rules;
  $("script").value = script;
  $("rules").scrollTop = $("script").scrollTop = 0;
  rulesChanged();
  const now = scenarios.find((it) => same(it, current()));
  const before = stored("before");
  $("scenario").replaceChildren(
    ...(now ? [] : [option("", t("書きかけ", "Draft"))]),
    ...scenarios.map((it) => option(it.name, it.name)),
    ...(before && !same(before, current()) ? [option("before", t("前の書きかけに戻す", "Back to the previous draft"))] : []),
  );
  $("scenario").value = now?.name ?? "";
}

function chooseTemplate(name) {
  const next = name === "before" ? stored("before") : scenarios.find((it) => it.name === name);
  if (!next) return;
  keep(current());
  store("new", next);
  fill(next);
  return run();
}

async function run() {
  clearTimeout(timer);
  $("status").textContent = t("実行中…", "running…");
  const rules = game.custom ? $("rules").value : editedRules();
  const result = game.custom
    ? await ask("runNew", $("format").value, rules, $("script").value)
    : rules === null
      ? await ask("run", entry, $("role").value, $("format").value, $("script").value)
      : await ask("runRules", entry, $("format").value, rules, $("script").value);
  if (result.cancelled) return;
  // コンパイルの誤りは「ルール:行:列: …」、実行時の誤りは「…(frog::clock の 248 行目)」。英語では `Rules:行:列: …` と `…(in frog::clock, line 248)`
  const at = rules !== null && !result.ok && result.text.match(/^(?:ルール|Rules):(\d+):|::\S+ の (\d+) 行目）|\(in \S+::\S+, line (\d+)\)/);
  wrong = at ? Number(at[1] ?? at[2] ?? at[3]) : 0;
  showWrong();
  $("note").textContent = result.note ?? "";
  $("note").hidden = !result.note;
  if (game.custom) {
    $("core").textContent = result.core || t("(ルールに誤りがあるので、変換できませんでした)", "(the rules have errors, so they could not be converted)");
    showMake(result);
  }
  playable = result.ok && entry === game.id && game.screen;
  $("replay").disabled = !playable;
  $("replay").title = entry === game.id ? "" : t("この台本は、画面のないルール集合のものです", "This script is for a rule set that has no screen");
  $("status").textContent = result.ok ? "" : t("エラー", "error");
  $("log").classList.toggle("error", !result.ok);
  $("log").textContent =
    result.text.length > LOG_MAX
      ? `${result.text.slice(0, LOG_MAX)}\n${t("…(長いので、ここまでを表示しています)", "… (too long; only the first part is shown)")}`
      : result.text;
}

/** ルール集合を選び、役割の一覧とコマンドの一覧を作り直す。 */
let choosing = 0;
async function chooseEntry(name) {
  const turn = ++choosing;
  entry = name;
  let result;
  do {
    result = await ask("describe", name);
  } while (result.cancelled && turn === choosing);
  if (result.cancelled) return;
  if (!result.ok) throw new Error(result.text);
  const info = JSON.parse(result.text);
  $("role").replaceChildren(
    option("", t("台本の指定", "As in the script")),
    option("referee", t("審判(全部見える)", "referee (sees everything)")),
    ...(info.roles ?? []).map((r) => option(r, r)),
  );
  $("role").disabled = !info.roles;
  $("pane-commands").replaceChildren(...commandList(info));
}

const element = (tag, text) => Object.assign(document.createElement(tag), { textContent: text });

function commandList(info) {
  const list = (specs) => {
    const ul = document.createElement("ul");
    for (const c of specs) {
      const li = document.createElement("li");
      li.append(element("code", [c.name, ...c.params.map((p) => `<${p.name}>`)].join(" ")));
      if (c.params.length) li.append(` ${c.params.map((p) => `${p.name}: ${p.type}`).join(t("、", ", "))}`);
      ul.append(li);
    }
    return ul;
  };
  const staging = info.commands.filter((c) => c.staging);
  const out = [element("h3", t("コマンド", "Commands")), list(info.commands.filter((c) => !c.staging))];
  if (staging.length) out.push(element("h3", t("仕込みのコマンド(局面づくり用)", "Staging commands (to set up positions)")), list(staging));
  out.push(element("h3", t("進め方", "Advancing the game")));
  const ul = document.createElement("ul");
  const help = [
    ["step 10", t(`10${info.step}進める`, "advance 10 steps")],
    [t("@30 <コマンド>", "@30 <command>"), t(`30${info.step}目まで進めてから行う`, "advance to step 30, then do it")],
    [t("repeat 3 <操作>", "repeat 3 <action>"), t("3回くり返す", "repeat it 3 times")],
    ["show", t("今の状態を出す", "print the current state")],
  ];
  if (info.status) help.push(["step until finished max 1000", t("決着まで進める(上限つき)", "advance until the game ends (with a limit)")]);
  if (info.starts?.length) help.push([`#!from ${info.starts[0]}`, t(`先頭に書くと途中の局面から始める(${info.starts.join("・")})`, `at the top, start from a prepared position (${info.starts.join(", ")})`)]);
  for (const [code, text] of help) {
    const li = document.createElement("li");
    li.append(element("code", code), ` ${text}`);
    ul.append(li);
  }
  out.push(ul);
  return out;
}

async function chooseScenario(name) {
  if (game.custom) return chooseTemplate(name);
  const s = scenarios.find((s) => s.name === name);
  if (!s) return;
  $("script").value = s.source;
  showLine();
  if (s.entry !== entry) await chooseEntry(s.entry);
  await run();
}

/** ゲームを開く。`shared` は共有リンクの中身。 */
let opening = 0;
async function open(id, shared = null) {
  const turn = ++opening;
  game = [NEW, ...games].find((g) => g.id === id) ?? games[0];
  original = null;
  $("game").value = game.id;
  showAbout();
  $("source").href = SOURCE + game.dir;
  $("replay").disabled = true;
  for (const id of ["about-new", "tab-core"]) $(id).hidden = !game.custom;
  $("about-edit").hidden = Boolean(game.custom);
  document.body.classList.toggle("making", Boolean(game.custom));
  if (!game.custom && !$("pane-core").hidden) showTab("script");
  if (game.custom) return openNew(turn, shared);
  const [list, rules] = await Promise.all([
    json(`games/${game.id}.json`),
    game.rules ? text(`rules/${game.id}.yomi`) : null,
  ]);
  if (turn !== opening) return;
  scenarios = list;
  original = rules;
  if (shared?.rules !== undefined && shared.game === game.id) drafts.set(game.id, shared.rules);
  $("rules").value = drafts.get(game.id) ?? original ?? "";
  $("rules").scrollTop = 0;
  rulesChanged();
  $("tab-rules").hidden = original === null;
  if (original === null && !$("pane-rules").hidden) showTab("script");
  play(null);
  const known = shared && scenarios.some((s) => s.entry === shared.entry);
  $("scenario").replaceChildren(...scenarios.map((s) => option(s.name, s.name)));
  if (known) {
    $("scenario").prepend(option("", t("共有された台本", "Shared script")));
    $("scenario").value = "";
    $("script").value = shared.script;
  } else {
    $("scenario").value = game.first;
    $("script").value = scenarios.find((s) => s.name === game.first).source;
  }
  showLine();
  await chooseEntry(known ? shared.entry : game.id);
  if (turn === opening) await run();
}

/** 「新しく作る」を開く。共有リンク・書きかけ・始めのひな形の順に探す。 */
async function openNew(turn, shared) {
  const all = await json("new.json");
  if (turn !== opening) return;
  templates = all;
  scenarios = templates[language()];
  choosing++; // 前のゲームのルール集合を、まだ選んでいる途中なら打ち切る
  entry = NEW.id;
  $("tab-rules").hidden = false;
  $("role").replaceChildren(option("", t("全部見える", "sees everything")));
  $("role").disabled = true;
  $("pane-commands").replaceChildren();
  made = "";
  play(null);
  const draft = stored("new");
  const link = shared && { rules: shared.rules ?? "", script: shared.script };
  if (link && !same(link, draft)) keep(draft);
  fill(link ?? draft ?? scenarios[0]);
  showTab("rules");
  await run();
}

// --- 「新しく作る」の画面(今の状態と、コマンドのボタン)---

/** ボタンを作ったときの宣言。変わらない間は作り直さない(打った値を残すため)。 */
let made = "";

function showMake({ info, state }) {
  // 実行できないルールの間は、前のボタンを押せないようにして残す
  $("make").toggleAttribute("inert", !info);
  $("make").classList.toggle("off", !info);
  if (!info) return;
  $("state").textContent = state || t("(show { … } を書くと、ここに状態が出ます)", "(write show { … } to see the state here)");
  const key = JSON.stringify(info);
  if (key === made) return;
  made = key;
  $("pane-commands").replaceChildren(...commandList(info));
  $("moves").replaceChildren(...info.commands.map(moveForm));
  $("step-one").hidden = info.on_step.length === 0;
}

/** コマンド1つ分のボタン。最後の引数が選ぶもの(enum・bool)なら、選べる値ごとにボタンにする。 */
function moveForm({ name, params }) {
  const form = document.createElement("form");
  const last = params.at(-1);
  const choices = last?.options.length ? last.options : null;
  form.append(element("code", name));
  const fields = (choices ? params.slice(0, -1) : params).map((p) => {
    const field = p.options.length ? document.createElement("select") : document.createElement("input");
    if (p.options.length) field.append(...p.options.map((o) => option(o, o)));
    else if (p.type === "int") Object.assign(field, { type: "number", step: 1, value: 1, required: true });
    const label = element("label", `${p.name} `);
    label.append(field);
    form.append(label);
    return field;
  });
  for (const choice of choices ?? [null]) {
    const button = element("button", choice ?? t("実行", "Run"));
    button.value = choice ?? "";
    form.append(button);
  }
  form.addEventListener("submit", (e) => {
    e.preventDefault();
    const args = [...fields.map((f) => f.value), ...(choices ? [e.submitter?.value || choices[0]] : [])];
    addLine([name, ...args.map(quoted)].join(" "));
  });
  return form;
}

/** 台本の引数にする。空白や記号を含めば引用符で囲む(`omochabox::quote_arg` が読む書き方)。 */
const quoted = (text) =>
  /^[\p{L}\p{N}_-]+$/u.test(text) ? text : `"${text.replaceAll("\\", "\\\\").replaceAll('"', '\\"').replaceAll("\n", "\\n")}"`;

/** 台本を `lines` にして流し直し、ログの終わりを見せる。 */
async function setLines(lines) {
  $("script").value = lines.length ? `${lines.join("\n")}\n` : "";
  $("script").scrollTop = $("script").scrollHeight;
  save();
  await run();
  $("log").scrollTop = $("log").scrollHeight;
}
const scriptLines = () => $("script").value.trimEnd().split("\n").filter((l, i, all) => l !== "" || all.length > 1);

/** 台本の終わりに1行足す。 */
const addLine = (line) => setLines([...scriptLines(), line]);

/** 終わりの `step N` の N を変える(続けて進めたときに、行を増やさない)。`step N` でなければ `null`。 */
function lastStep(lines, by) {
  const m = lines.at(-1)?.match(/^step(?: (\d+))?$/);
  if (!m) return null;
  const n = Number(m[1] ?? 1) + by;
  return [...lines.slice(0, -1), ...(n > 0 ? [`step ${n}`] : [])];
}
$("step-one").addEventListener("click", () => setLines(lastStep(scriptLines(), 1) ?? [...scriptLines(), "step 1"]));
$("undo").addEventListener("click", () => setLines(lastStep(scriptLines(), -1) ?? scriptLines().slice(0, -1)));
$("clear").addEventListener("click", () => {
  keep(current());
  const rules = $("rules").value;
  store("new", { rules, script: "" });
  fill({ rules, script: "" });
  return run();
});

// --- 操作 ---

const failed = (e) => {
  $("status").textContent = t("エラー", "error");
  $("log").classList.add("error");
  $("log").textContent = t(`読み込めませんでした: ${e.message}`, `cannot load: ${e.message}`);
};

$("game").addEventListener("change", () => {
  history.replaceState(null, "", location.pathname);
  open($("game").value).catch(failed);
});
$("scenario").addEventListener("change", () => chooseScenario($("scenario").value).catch(failed));
$("wrong").addEventListener("click", () => {
  showTab("rules");
  const rules = $("rules");
  rules.scrollTop = (wrong - 1) * parseFloat(getComputedStyle(rules).lineHeight) - rules.clientHeight / 3;
  showWrong();
});
/** 「新しく作る」を書き換えたら残す。 */
function save() {
  if (!game.custom) return;
  store("new", current());
  if ($("scenario").options[0].value !== "") $("scenario").prepend(option("", t("書きかけ", "Draft")));
  $("scenario").value = "";
}
$("script").addEventListener("input", () => {
  save();
  edited();
});
$("rules").addEventListener("input", () => {
  save();
  rulesChanged();
  edited();
});
$("reset").addEventListener("click", () => {
  if (!confirm(t("書き換えたルールを消して、元のルールに戻しますか?", "Discard your edits and restore the original rules?"))) return;
  $("rules").value = original;
  rulesChanged();
  edited();
});
$("role").addEventListener("change", run);
$("format").addEventListener("change", run);
$("restart").addEventListener("click", () => play(null));
$("replay").addEventListener("click", () => playable && play($("script").value));

$("share").addEventListener("click", async () => {
  const rules = game.custom ? $("rules").value : (editedRules() ?? undefined);
  const hash = await encode({ game: game.id, entry, script: $("script").value, rules });
  history.replaceState(null, "", `#${hash}`);
  try {
    await navigator.clipboard.writeText(location.href);
    $("share").textContent = t("コピーしました", "Copied");
  } catch {
    $("share").textContent = t("アドレス欄からコピーしてください", "Copy it from the address bar");
  }
  setTimeout(() => ($("share").textContent = t($("share").dataset.ja, $("share").dataset.en)), 2500);
});

const TABS = ["script", "rules", "core", "commands"];
function showTab(tab) {
  for (const t of TABS) {
    $(`tab-${t}`).setAttribute("aria-selected", String(t === tab));
    $(`pane-${t}`).hidden = t !== tab;
  }
}
for (const tab of TABS) $(`tab-${tab}`).addEventListener("click", () => showTab(tab));

/** 言葉の変わる、ゲームの説明まわり。 */
function showAbout() {
  $("about").textContent = say(game, "about");
  $("controls").textContent = game.controls ? t(`操作: ${game.controls}`, `Controls: ${game.en.controls}`) : "";
  $("samples-name").textContent = game.custom ? t("ひな形", "Template") : t("見本", "Sample");
}

function showLanguage() {
  translate();
  $("lang").textContent = t("English", "日本語");
}

/** 言葉を切り替える。遊んでいる画面・書きかけ・選んでいるものは、そのまま残す。 */
$("lang").addEventListener("click", async () => {
  toggle();
  showLanguage();
  if (!game) return;
  for (const g of [NEW, ...games]) [...$("game").options].find((o) => o.value === g.id).textContent = say(g, "title");
  showAbout();
  showMode();
  made = "";
  if (game.custom) {
    // ひな形のままなら、今の言葉のひな形に替える。書きかけは変えない
    const i = scenarios.findIndex((it) => same(it, current()));
    scenarios = templates[language()];
    $("role").replaceChildren(option("", t("全部見える", "sees everything")));
    fill(scenarios[i] ?? current());
  } else {
    const shared = $("scenario").options[0];
    if (shared?.value === "") shared.textContent = t("共有された台本", "Shared script");
    const role = $("role").value;
    await chooseEntry(entry);
    $("role").value = role;
  }
  await run().catch(failed);
});

async function start() {
  showLanguage();
  games = await json("games.json");
  $("game").replaceChildren(...[NEW, ...games].map((g) => option(g.id, say(g, "title"))));
  const shared = await decode(location.hash);
  await open(shared?.game ?? games[0].id, shared);
}
addEventListener("hashchange", () => start().catch(failed));
start().catch(failed);
