// playground を dist/ に書き出す。使うのは cargo と Node だけ(npm のパッケージは要らない)。
//
//   rustup target add wasm32-unknown-unknown
//   node playground/build.mjs
//   node playground/serve.mjs      # http://localhost:8000/
import { execFileSync } from "node:child_process";
import { cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));
const root = dirname(here);
const dist = join(here, "dist");
const target = "wasm32-unknown-unknown";
const games = JSON.parse(readFileSync(join(here, "games.json"), "utf8"));

/** 画面のあるゲーム(爆弾にはない)。 */
const screens = games.filter((g) => g.package);

const cargo = (cwd, ...args) =>
  execFileSync("cargo", args, { cwd, stdio: ["ignore", "pipe", "inherit"], maxBuffer: 1 << 28 }).toString();
const metadata = (cwd, ...args) => JSON.parse(cargo(cwd, "metadata", "--format-version", "1", ...args));

// 1. wasm: 画面12本(本体の workspace)、ログ(log/)、yomi で書き換えたルールのログと画面(rules/)
cargo(root, "build", "--release", "--locked", "--target", target, ...screens.flatMap((g) => ["-p", `${g.package}-view`]));
for (const dir of ["log", "rules"]) cargo(join(here, dir), "build", "--release", "--target", target);

rmSync(dist, { recursive: true, force: true });
mkdirSync(join(dist, "wasm"), { recursive: true });
cpSync(join(here, "src"), dist, { recursive: true });

const meta = metadata(root, "--locked");
const wasm = (dir, name, as) => cpSync(join(dir, target, "release", `${name}.wasm`), join(dist, "wasm", `${as}.wasm`));
for (const g of screens) wasm(meta.target_directory, g.bin, g.id);
wasm(metadata(join(here, "log"), "--no-deps").target_directory, "playground_log", "log");
const rules = metadata(join(here, "rules"));
wasm(rules.target_directory, "playground_rules", "rules");
wasm(rules.target_directory, "frog-rules", "frog-rules");

// 2. Macroquad の JavaScript は、使っている版のクレートに入っているものをそのまま置く
const find = (meta, name) => meta.packages.find((p) => p.name === name);
for (const name of ["macroquad", "miniquad"])
  if (find(meta, name).version !== find(rules, name).version)
    throw new Error(`playground/rules の ${name} の版が本体の workspace と違う(Cargo.lock を合わせる)`);
const macroquad = find(meta, "macroquad");
cpSync(join(dirname(macroquad.manifest_path), "js", "mq_js_bundle.js"), join(dist, "mq_js_bundle.js"));

// 3. 台本。scenarios/ の直下はゲームのルール集合、下のディレクトリはその名前のルール集合のもの
const scenarios = (g) => {
  const list = [];
  const walk = (dir, entry, prefix) => {
    for (const e of readdirSync(dir, { withFileTypes: true }).sort((a, b) => (a.name < b.name ? -1 : 1))) {
      if (e.isDirectory()) walk(join(dir, e.name), e.name, `${prefix}${e.name}/`);
      else if (e.name.endsWith(".scn"))
        list.push({ name: prefix + e.name, entry, source: readFileSync(join(dir, e.name), "utf8") });
    }
  };
  walk(join(root, g.dir, "scenarios"), g.id, "");
  if (!list.some((s) => s.name === g.first)) throw new Error(`${g.id}: 台本 ${g.first} がない`);
  return list;
};
mkdirSync(join(dist, "games"));
mkdirSync(join(dist, "rules"));
for (const g of games) if (g.rules) cpSync(join(root, g.rules), join(dist, "rules", `${g.id}.yomi`));
for (const g of games) writeFileSync(join(dist, "games", `${g.id}.json`), JSON.stringify(scenarios(g)));
writeFileSync(
  join(dist, "games.json"),
  JSON.stringify(games.map(({ package: screen, bin: _, ...rest }) => ({ ...rest, screen: Boolean(screen), rules: Boolean(rest.rules) }))),
);
// 「新しく作る」のひな形(始めの1つが、初めて開いたときの中身)
// 英語のページのひな形は `<名前>.en.rule.yomi` と `<名前>.en.scn`。並びは日本語と同じにする(言葉を切り替えたときに、同じ位置のものへ替えるため)
const template = (name, id) => {
  const [rules, script] = ["rule.yomi", "scn"].map((ext) => readFileSync(join(here, "new", `${id}.${ext}`), "utf8"));
  return { name, rules, script };
};
writeFileSync(
  join(dist, "new.json"),
  JSON.stringify({
    ja: [
      template("数を増やす(いちばん小さい形)", "empty"),
      template("爆弾(毎ステップのルール)", "bomb"),
      template("さいころ(乱数と、選ぶ引数)", "dice"),
      template("三目並べ(2人で対戦。役割と入力待ち)", "line3"),
    ],
    en: [
      template("Counter (the smallest form)", "empty.en"),
      template("Bomb (a rule for every step)", "bomb.en"),
      template("Dice (randomness, and arguments to choose from)", "dice.en"),
      template("Tic-tac-toe (two players; roles and waiting for input)", "line3.en"),
    ],
  }),
);
if (!existsSync(join(dist, "index.html"))) throw new Error("index.html がない");
console.log(`書き出した: ${dist}`);
