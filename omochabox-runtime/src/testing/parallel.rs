//! Splits the seeds and runs `Fuzz` in parallel ([`parallel`]).

use std::num::NonZeroUsize;
use std::thread;

use omochabox::RuleSet;

use super::FuzzRun;

/// Splits the seeds into `threads` groups and calls `make` (a function that builds and runs a `Fuzz`) for each group on its
/// own thread. The results are joined in the order of the seeds, so they equal those of `Fuzz::seeds(seeds).run()` on one
/// thread (each seed runs independently and is decided by the seed alone).
///
/// With `threads` = 0, it uses the number of available cores (`std::thread::available_parallelism`).
/// A `Fuzz` can borrow bots and functions, so it cannot be passed across threads. That is why you pass a function that
/// takes the seeds of a group and builds a `Fuzz`, and not the `Fuzz` itself.
///
/// Note: the check of `Fuzz::command` for commands that were never generated runs per group. With small groups, it may
/// report a command that did appear in another group. Bots (`Fuzz::policy`) do not have this check.
///
/// ```ignore
/// let runs = testing::parallel(1..=1000, 0, |seeds| {
///     Fuzz::<Rules>::from_start(start).seeds(seeds).policy(Builders).run()
/// });
/// let tally = Tally::of(&runs); // the same tally as on one thread
/// ```
///
/// # Panics
///
/// If `make` panics (for example, because an invariant broke), this panics too.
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

/// Splits the seeds, in order, into at most `n` groups (sizes differ by at most 1; no group is empty).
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
