# misc

| 項目 | クレート | 内容 |
|---|---|---|
| [patterns](patterns) | `misc-patterns` | カタログの足場(`cargo omochabox pattern apply`)を代表的な引数で生成したもの。コンパイルとテストが通ることと、生成し直した中身と同じことを確かめる |
| [purity](purity) | `misc-purity` | tips・tutorial・game のルールのファイルが runtime・描画・入力・音に依存しないことをソースで検査する(テストのみ) |

エンジンやスクリプトとの連携は workspace の外の [omochabox-bevy](../../omochabox-bevy)・[omochabox-godot](../../omochabox-godot)・[omochabox-yomi](../../omochabox-yomi) にあります(どれも新しい Rust を要求し、MSRV の検証と共存できないため)。
