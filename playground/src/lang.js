// ページの言葉(日本語か英語)。始めはブラウザの言葉に合わせ、切り替えたらこのブラウザに残す。
// 見本のゲームの文言(ログ)・台本・ルールの中身は変えない。

const KEY = "omochabox-lang";

const first = () => {
  try {
    const kept = localStorage.getItem(KEY);
    if (kept === "ja" || kept === "en") return kept;
  } catch {
    // 保存できない設定のブラウザでは、毎回ブラウザの言葉から始める
  }
  return /^ja\b/i.test(navigator.language) ? "ja" : "en";
};
let lang = first();

export const language = () => lang;
/** 今の言葉の文を選ぶ。 */
export const t = (ja, en) => (lang === "en" ? en : ja);

/** 言葉を切り替えて、残す。画面に出すのは `translate` と、呼ぶ側。 */
export function toggle() {
  lang = t("en", "ja");
  try {
    localStorage.setItem(KEY, lang);
  } catch {
    // 残せなくても、切り替えはできる
  }
}

/**
 * HTML に書いた文を今の言葉にする。`data-en` は中の文、`data-en-label` は読み上げの名前(aria-label)の英語。
 * 中にリンクなどがある文は、`lang="ja"` と `lang="en"` の両方を書き、CSS が片方だけを見せる。
 */
export function translate() {
  document.documentElement.lang = lang;
  for (const e of document.querySelectorAll("[data-en]")) {
    e.dataset.ja ??= e.textContent;
    e.textContent = t(e.dataset.ja, e.dataset.en);
  }
  for (const e of document.querySelectorAll("[data-en-label]")) {
    e.dataset.jaLabel ??= e.getAttribute("aria-label");
    e.setAttribute("aria-label", t(e.dataset.jaLabel, e.dataset.enLabel));
  }
}
