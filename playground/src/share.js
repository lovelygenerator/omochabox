// 共有リンク。ゲーム・ルール集合・台本(と、書き換えたルール)を、縮めてアドレスの # の後ろに入れる(サーバには何も送らない)。

const pipe = async (bytes, stream) => new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(stream)).arrayBuffer());

/** `{ game, entry, script, rules? }` を `#` の後ろの文字列にする。 */
export async function encode(state) {
  const bytes = await pipe(new TextEncoder().encode(JSON.stringify(state)), new CompressionStream("deflate-raw"));
  let text = "";
  for (const b of bytes) text += String.fromCharCode(b);
  return `s=${btoa(text).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "")}`;
}

/** `encode` の逆。共有リンクでなければ・壊れていれば `null`。 */
export async function decode(hash) {
  const m = /^#?s=([\w-]+)$/.exec(hash);
  if (!m) return null;
  try {
    const bytes = Uint8Array.from(atob(m[1].replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
    const state = JSON.parse(new TextDecoder().decode(await pipe(bytes, new DecompressionStream("deflate-raw"))));
    const ok = ["game", "entry", "script"].every((k) => typeof state?.[k] === "string");
    return ok && ["undefined", "string"].includes(typeof state.rules) ? state : null;
  } catch {
    return null;
  }
}
