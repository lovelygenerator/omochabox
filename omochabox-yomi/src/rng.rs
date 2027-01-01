//! yomi の乱数(`std::rand` の `rand::Rng`)と `omochabox::Rng` の受け渡し。
//!
//! どちらも xoshiro256++ で、シードの広げ方と範囲への写し方も同じなので、同じシードからは同じ列になる。
//! yomi の標準の型をそのまま使い、yomi に無い `jump` だけを [`JumpPackage`] で足す。

use yomi_core::{Ctx, Mut, Package, PackageReg};
use yomi_std::rand::Rng as ScriptRng;

/// `omochabox::Rng` を、yomi の値として持てる `rand::Rng` にする(同じ内部状態)。
pub fn to_script_rng(rng: &omochabox::Rng) -> ScriptRng {
    ScriptRng::try_from(rng.state()).expect("omochabox::Rng の状態はすべて 0 にならない")
}

/// yomi の `rand::Rng` を `omochabox::Rng` にする(同じ内部状態)。
pub fn from_script_rng(rng: ScriptRng) -> omochabox::Rng {
    omochabox::Rng::from_state(rng.into()).expect("rand::Rng の状態はすべて 0 にならない")
}

/// yomi の `rand::Rng` に `omochabox::jump(&mut r)` を足すパッケージ。[`crate::Script::new`] が登録する。
///
/// `jump` は `omochabox::Rng::jump` と同じく 2^128 回分進め、1つのシードから重ならない列を作る。
/// yomi の `r.split()`(次の 64 ビットを種にした別の列)とは列が違うので、Rust 側で `jump` を使うルールを移すときはこちらを使う。
pub struct JumpPackage;

impl Package for JumpPackage {
    const NAME: &'static str = "omochabox";
    const RULES_VERSION: u32 = 2;
    type State = ();
    type Persistent = ();
    type Cues = ();

    fn register(reg: &mut PackageReg<'_, Self>) {
        reg.query(
            "omochabox::jump",
            |_: &Ctx<JumpPackage>, r: Mut<ScriptRng>| {
                let mut rng = from_script_rng(*r.borrow());
                rng.jump();
                *r.borrow_mut() = to_script_rng(&rng);
            },
        )
        .doc("2^128 回分進める(1つのシードから重ならない列を作る。omochabox::Rng::jump と同じ)")
        .param_names(&["r"]);
    }
}
