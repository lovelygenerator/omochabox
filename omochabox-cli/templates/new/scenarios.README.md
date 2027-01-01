# 台本

ルール集合ごとのディレクトリに台本 `*.scn` と期待ログ `*.expected.txt` を置く。

- 動かす: `cargo run -p {{sim}} -- <ルール集合> scenarios/<ルール集合>/<名前>.scn`
- 期待ログを作る(ログを読んで確かめてから): `BLESS=1 cargo test -p {{sim}} --test scenarios`
