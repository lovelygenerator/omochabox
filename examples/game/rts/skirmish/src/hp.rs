/// 体力。0 になると倒れる。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Hp(pub u32);

impl Hp {
    pub fn is_zero(self) -> bool {
        self.0 == 0
    }

    /// ダメージを受けた後の体力(0未満にはならない)。
    pub fn damaged(self, amount: u32) -> Hp {
        Hp(self.0.saturating_sub(amount))
    }
}
