//! かえるの川わたりを Godot に見せる薄いクラス。ルールは書かない。
//!
//! `FrogSim` は Godot のノードで、GDScript からは次のように使う(`project/main.gd`)。
//! - `submit("hop up")` でコマンドを溜め、`step()` で当てて1ティック進める
//! - `rule_event(kind, data)` シグナルで出来事を受け取る
//! - `view()` を読んで描く。`board()` は変わらない盤の定義

use godot::prelude::*;
use omochabox_godot::{message, Host, Present};
use omochabox_runtime::sync::state_hash;
use tutorial_frog::frog::data::{LaneKind, GOAL_Y, H, LANES, NESTS, W};
use tutorial_frog::frog::rules::Rules;
use tutorial_frog::frog::{Crossing, End, Event, Phase, Pos};

struct Frog;

#[gdextension]
unsafe impl ExtensionLibrary for Frog {}

fn cell(p: Pos) -> Vector2i {
    Vector2i::new(i32::from(p.x), i32::from(p.y))
}

/// 決着の名前。
fn result(end: End) -> &'static str {
    match end {
        End::Clear => "clear",
        End::GameOver => "game_over",
    }
}

struct FrogView;

impl Present for FrogView {
    type Rules = Rules;

    fn event(event: &Event) -> VarDictionary {
        let mut d = VarDictionary::new();
        match event {
            Event::Started { seed } => d.set("seed", *seed as i64),
            Event::Hopped { to } | Event::Carried { to } => d.set("to", cell(*to)),
            Event::Died { cause, at } => {
                d.set("cause", cause.to_string().as_str());
                d.set("at", cell(*at));
            }
            Event::Respawned { lives } => d.set("lives", i64::from(*lives)),
            Event::NestFilled { nest, bonus } => {
                d.set("nest", i64::from(*nest));
                d.set(
                    "at",
                    cell(Pos {
                        x: NESTS[usize::from(*nest)],
                        y: GOAL_Y,
                    }),
                );
                d.set("bonus", i64::from(*bonus));
            }
            Event::DragonflyAppeared { nest } | Event::DragonflyLeft { nest } => {
                d.set("nest", i64::from(*nest));
            }
            Event::Finished { result: end } => d.set("result", result(*end)),
            Event::Ignored { reason } => d.set("reason", reason.to_string().as_str()),
        }
        d
    }

    fn view(s: &Crossing) -> VarDictionary {
        // 車・丸太のあるマス(列ごと。LANES の順)
        let lanes: VarArray = LANES
            .iter()
            .map(|lane| {
                let xs: PackedInt32Array = (0..W)
                    .filter(|&x| s.occupied(x, lane.y))
                    .map(i32::from)
                    .collect();
                xs.to_variant()
            })
            .collect();
        let offsets: PackedInt32Array = s.offsets.iter().map(|&o| i32::from(o)).collect();
        let nests: PackedInt32Array = s.nests.iter().map(|&n| i32::from(n)).collect();
        let phase = match s.phase {
            Phase::Ready => "ready",
            Phase::Playing => "playing",
            Phase::Finished(end) => result(end),
        };
        let mut d = VarDictionary::new();
        d.set("phase", phase);
        d.set("frog", cell(s.frog));
        d.set("lanes", &lanes);
        d.set("offsets", &offsets);
        d.set("nests", &nests);
        d.set("dragonfly", s.dragonfly.map_or(-1, |f| i64::from(f.nest)));
        d.set("score", i64::from(s.score));
        d.set("lives", i64::from(s.lives));
        d.set("time_left", i64::from(s.time_left));
        d
    }
}

/// かえるの川わたりを動かすノード。
#[derive(GodotClass)]
#[class(base = Node, init)]
struct FrogSim {
    host: Host<Rules>,
    base: Base<Node>,
}

#[godot_api]
impl FrogSim {
    /// ルールの出来事。`kind` は種類(`Hopped` など)、`data` はその中身
    #[signal]
    fn rule_event(kind: StringName, data: VarDictionary);

    /// コマンドの1行を溜める。次の `step` で当たる。読めなければエラーの文言を返す(成功は空)
    #[func]
    fn submit(&mut self, line: GString) -> GString {
        message(self.host.submit(&line.to_string()))
    }

    /// 溜めたコマンドを当てて1ティック進める
    #[func]
    fn step(&mut self) {
        for event in self.host.step() {
            let (kind, data) = (FrogView::kind(&event), FrogView::event(&event));
            self.signals().rule_event().emit(&kind, &data);
        }
    }

    /// 最初から始める(`start` を待つ局面に戻す)
    #[func]
    fn reset(&mut self) {
        self.host = Host::default();
    }

    /// 台本を再生する。読めなければエラーの文言を返す(成功は空)
    #[func]
    fn play(&mut self, source: GString) -> GString {
        message(self.host.play(&source.to_string()))
    }

    /// 台本のコマンドが残っているか
    #[func]
    fn playing(&self) -> bool {
        self.host.playing()
    }

    /// 進めたティックの数
    #[func]
    fn tick(&self) -> i64 {
        self.host.tick() as i64
    }

    /// 画面に要る状態
    #[func]
    fn view(&self) -> VarDictionary {
        FrogView::view(self.host.state())
    }

    /// 状態のハッシュ(Rust だけで動かしたときと一致するかの確認用)
    #[func]
    fn state_hash(&self) -> GString {
        GString::from(format!("{:016x}", state_hash(self.host.state())).as_str())
    }

    /// 変わらない盤の定義(大きさ・列・巣)
    #[func]
    fn board() -> VarDictionary {
        let lanes: VarArray = LANES
            .iter()
            .map(|lane| {
                let mut d = VarDictionary::new();
                d.set("y", i64::from(lane.y));
                d.set("river", lane.kind == LaneKind::River);
                d.set("dir", i64::from(lane.dir));
                d.to_variant()
            })
            .collect();
        let nests: PackedInt32Array = NESTS.iter().map(|&x| i32::from(x)).collect();
        let mut d = VarDictionary::new();
        d.set("size", Vector2i::new(i32::from(W), i32::from(H)));
        d.set("lanes", &lanes);
        d.set("nests", &nests);
        d
    }
}
