use flag::rules::{Command, Rules};
use flag::Flag;
use omochabox_runtime::sync::{
    first_desync, state_hash, CommandQueue, PlayerCommand, PlayerId, RejectReason,
};
use omochabox_runtime::{Runtime, ValueRuntime};

/// 引数は (ティック, プレイヤー番号, プレイヤー内の送信順, コマンド)。
fn pc(tick: u64, player: u32, seq: u32, command: Command) -> PlayerCommand<Command> {
    PlayerCommand::new(tick, PlayerId(player), seq, command)
}

fn take(player: u32) -> Command {
    Command::Take { player }
}

/// 3つのコマンドを、指定した順に届けて1ステップ進めた結果。
fn run(order: &[usize]) -> Flag {
    let cmds = [
        pc(0, 3, 0, take(3)),
        pc(0, 1, 0, take(1)),
        pc(0, 2, 0, take(2)),
    ];
    let mut rt = ValueRuntime::<Rules>::default();
    let mut queue = CommandQueue::<Rules>::new();
    for &i in order {
        queue.submit(rt.tick(), cmds[i].clone()).unwrap();
    }
    queue.advance(&mut rt);
    *rt.state()
}

#[test]
fn 届いた順がどうでも番号の小さいプレイヤーが取る() {
    let orders = [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ];
    for order in orders {
        assert_eq!(run(&order).owner, Some(1), "届いた順 {order:?}");
    }
}

#[test]
fn 同じプレイヤーのコマンドは送信順に適用される() {
    let mut rt = ValueRuntime::<Rules>::default();
    let mut queue = CommandQueue::<Rules>::new();
    // 後に送ったものが先に届いても、seq の順(取る → 離す)に適用される
    queue
        .submit(0, pc(0, 1, 1, Command::Release { player: 1 }))
        .unwrap();
    queue.submit(0, pc(0, 1, 0, take(1))).unwrap();
    queue.advance(&mut rt);
    assert_eq!(rt.state().owner, None);
    assert_eq!(rt.state().changes, 2);
}

#[test]
fn 遅れて届いたコマンドと重複は受け付けない() {
    let mut queue = CommandQueue::<Rules>::new();
    // 今はティック3。ティック2のコマンドは遅すぎる(勝手に巻き戻さない)
    assert_eq!(
        queue.submit(3, pc(2, 1, 0, take(1))),
        Err(RejectReason::TooLate { tick: 2, now: 3 })
    );
    queue.submit(3, pc(3, 1, 0, take(1))).unwrap();
    // 同じ (ティック, プレイヤー, 送信順) をもう一度は受け付けない
    assert_eq!(
        queue.submit(3, pc(3, 1, 0, take(2))),
        Err(RejectReason::Duplicate)
    );
    assert_eq!(queue.len(), 1);
}

#[test]
fn 先のティックのコマンドはそのティックまで待つ() {
    let mut rt = ValueRuntime::<Rules>::default();
    let mut queue = CommandQueue::<Rules>::new();
    queue.submit(0, pc(2, 1, 0, take(1))).unwrap();
    queue.advance(&mut rt);
    queue.advance(&mut rt);
    assert_eq!(rt.state().owner, None);
    queue.advance(&mut rt); // ティック2のステップ
    assert_eq!(rt.state().owner, Some(1));
}

#[test]
fn 状態ハッシュで食い違いに気づける() {
    let same = (state_hash(&run(&[0, 1, 2])), state_hash(&run(&[2, 1, 0])));
    assert_eq!(same.0, same.1);
    assert_ne!(
        state_hash(&Flag::default()),
        state_hash(&Flag {
            owner: Some(1),
            changes: 1
        })
    );

    // ティックごとの (ティック, ハッシュ) の列を比べると、最初にずれたティックが分かる
    let a = [(1, 10), (2, 20), (3, 30)];
    let b = [(1, 10), (2, 21), (3, 31)];
    assert_eq!(first_desync(&a, &a), None);
    assert_eq!(first_desync(&a, &b), Some(2));
}
