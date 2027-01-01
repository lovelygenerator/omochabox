//! シードを分けて `Fuzz` を並列に流す([`parallel`])。

use std::num::NonZeroUsize;
use std::thread;

use omochabox::RuleSet;

use super::FuzzRun;

/// シードの列を `threads` 個のまとまりに分け、まとまりごとに `make`(`Fuzz` を組んで流す関数)を別のスレッドで呼ぶ。
/// 結果はシードの順につなげて返すので、`Fuzz::seeds(seeds).run()` を1つのスレッドで流したのと同じ列になる
/// (各シードの実行は互いに独立で、シードだけで決まるため)。
///
/// `threads` が 0 なら、使えるコアの数(`std::thread::available_parallelism`)にする。
/// `Fuzz` は遊び手や関数を借りて持てるのでスレッドをまたいで渡せない。そのため `Fuzz` そのものではなく、
/// まとまりのシードを受け取って `Fuzz` を組み立てる関数を渡す。
///
/// 注意: `Fuzz::command` の生成漏れの検査はまとまりごとに行う。まとまりが小さいと、別のまとまりでは
/// 出たコマンドを「生成されない」と判定しうる。遊び手(`Fuzz::policy`)はこの検査をしない。
///
/// ```ignore
/// let runs = testing::parallel(1..=1000, 0, |seeds| {
///     Fuzz::<Rules>::from_start(start).seeds(seeds).policy(Builders).run()
/// });
/// let tally = Tally::of(&runs); // 1つのスレッドで流したときと同じ集計
/// ```
///
/// # Panics
///
/// `make` が panic したとき(不変条件が崩れたときなど)、そのまま panic する。
pub fn parallel<R, F>(
    seeds: impl IntoIterator<Item = u64>,
    threads: usize,
    make: F,
) -> Vec<FuzzRun<R>>
where
    R: RuleSet,
    FuzzRun<R>: Send,
    F: Fn(Vec<u64>) -> Vec<FuzzRun<R>> + Sync,
{
    let seeds: Vec<u64> = seeds.into_iter().collect();
    let threads = if threads == 0 {
        thread::available_parallelism().map_or(1, NonZeroUsize::get)
    } else {
        threads
    };
    let chunks = chunk(&seeds, threads);
    if chunks.len() <= 1 {
        return make(seeds);
    }
    let make = &make;
    thread::scope(|scope| {
        let handles: Vec<_> = chunks
            .into_iter()
            .map(|c| scope.spawn(move || make(c)))
            .collect();
        let mut runs = Vec::with_capacity(seeds.len());
        for handle in handles {
            match handle.join() {
                Ok(part) => runs.extend(part),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        runs
    })
}

/// シードを順を保ったまま `n` 個以下のまとまりに分ける(大きさの差は 1 以内。空のまとまりは作らない)。
fn chunk(seeds: &[u64], n: usize) -> Vec<Vec<u64>> {
    let n = n.clamp(1, seeds.len().max(1));
    let base = seeds.len() / n;
    let extra = seeds.len() % n;
    let mut out = Vec::with_capacity(n);
    let mut at = 0;
    for i in 0..n {
        let len = base + usize::from(i < extra);
        if len > 0 {
            out.push(seeds[at..at + len].to_vec());
        }
        at += len;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::chunk;

    #[test]
    fn まとまりは順を保ち_大きさの差は1以内() {
        let seeds: Vec<u64> = (1..=10).collect();
        let parts = chunk(&seeds, 3);
        assert_eq!(parts, [vec![1, 2, 3, 4], vec![5, 6, 7], vec![8, 9, 10]]);
        assert_eq!(chunk(&seeds, 20).len(), 10);
        assert_eq!(chunk(&[], 4), Vec::<Vec<u64>>::new());
    }
}
