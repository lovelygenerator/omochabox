//! omochabox のルールの中身を yomi(スクリプト言語)の純粋な `fn` で書くための連携。
//!
//! - コマンドの型と一覧(`Command`・`COMMANDS`・`ON_STEP`)は、これまでどおり Rust の `#[omochabox::rules]` で宣言する。
//!   各ルールの関数は [`Script::apply`] で yomi の `fn` を呼ぶだけにする(コアの `RuleSet` は変えない)
//! - 状態は yomi の値のまま [`State`] に持つ。Rust の型に変換しないので、境界を越えるのはコマンドの引数とイベントだけ
//! - yomi の `fn` は `fn 名前(s: 状態, 引数...) -> (状態, list<イベント>)` の形にする。イベントは Rust の型
//!   (`#[derive(YomiType)]` してパッケージで登録したもの)で返し、表示(`Narrate`)は Rust の型のまま書ける
//! - 乱数は yomi の標準の `rand::Rng`(`use std::rand`)を状態に持つ。`omochabox::Rng` と同じ生成器・同じ写し方なので、
//!   同じシードからは同じ値になり、Rust へ移したときに同じ台本から同じ期待ログが出る。Rust との受け渡しは
//!   [`to_script_rng`]・[`from_script_rng`]、yomi に無い `jump` は `omochabox::jump(&mut r)`([`JumpPackage`])
//!
//! ```ignore
//! struct BombScript;
//! impl omochabox_yomi::ScriptRules for BombScript {
//!     fn script() -> &'static Script { todo!("OnceLock に置いた Script を返す") }
//! }
//! pub type Outcome = omochabox::Outcome<State<BombScript>, Event>;
//!
//! #[omochabox::rules]
//! pub mod rules {
//!     use super::*;
//!     #[rule(command)]
//!     pub fn light(state: State<BombScript>, fuse: i64) -> Outcome {
//!         BombScript::script().apply("bomb::light", state, vec![fuse.into_value()])
//!     }
//! }
//! ```
#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, TryLockError};

pub use yomi_core;
use yomi_core::{
    compile, CompileOptions, Diagnostic, FnEntry, FromValue, Program, Registry, RegistryError,
    Source, Value, Vm, VmConfig, VmError,
};
pub use yomi_std;

mod rng;
pub use rng::{from_script_rng, to_script_rng, JumpPackage};

/// 読み込みに失敗した理由。
#[derive(Debug)]
pub enum Error {
    /// 登録表(パッケージ・型)の登録に失敗した
    Registry(RegistryError),
    /// スクリプトのコンパイルに失敗した(診断の一覧)
    Compile(Vec<Diagnostic>),
    /// VM を作れなかった
    Vm(VmError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Registry(e) => write!(f, "登録表: {e:?}"),
            Error::Compile(ds) => {
                write!(f, "コンパイル:")?;
                for d in ds {
                    write!(f, " {d:?}")?;
                }
                Ok(())
            }
            Error::Vm(e) => write!(f, "VM: {e:?}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<RegistryError> for Error {
    fn from(e: RegistryError) -> Self {
        Error::Registry(e)
    }
}

/// コンパイル済みのスクリプトと、`fn` を呼ぶための VM。
///
/// `RuleSet` の関数は `self` を持たないので、ルール集合ごとに1つを `static`(`OnceLock`)に置き、
/// [`ScriptRules::script`] で返す。`fn` の呼び出しは VM の状態を変えないので、どの VM で呼んでも結果は同じになる。
/// VM はスレッドごとに決まった置き場のものを使い、最初に使うときに作る。1つの VM(や1つの鍵)を全スレッドで
/// 取り合うと、`testing::parallel` で流したときに1スレッドより遅くなる。
pub struct Script {
    program: Arc<Program>,
    registry: Arc<Registry>,
    slots: [Slot; SLOTS],
}

/// VM の置き場の数。これより多いスレッドで同時に呼ぶと、待つことがある(結果は変わらない)。
const SLOTS: usize = 32;

/// VM の置き場。隣の置き場の鍵と同じキャッシュの行に載らないように離す。
#[derive(Default)]
#[repr(align(128))]
struct Slot(Mutex<Option<Worker>>);

impl Slot {
    /// 呼び出しの途中で panic した VM は使い回さず、作り直させる。
    fn discard<'a>(
        &self,
        mut worker: MutexGuard<'a, Option<Worker>>,
    ) -> MutexGuard<'a, Option<Worker>> {
        *worker = None;
        self.0.clear_poison();
        worker
    }
}

/// このスレッドが最初に試す置き場。
fn home() -> usize {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    thread_local!(static HOME: usize = NEXT.fetch_add(1, Ordering::Relaxed) % SLOTS);
    HOME.with(|h| *h)
}

/// VM と、それで呼んだことのある `fn` の入口。
struct Worker {
    program: Arc<Program>,
    vm: Vm<'static>,
    entries: BTreeMap<String, FnEntry>,
}

impl Worker {
    fn new(program: Arc<Program>, registry: &Arc<Registry>) -> Result<Self, VmError> {
        let vm = Vm::new_shared(
            program.clone(),
            registry.clone(),
            VmConfig::default().start(""),
        )?;
        Ok(Worker {
            program,
            vm,
            entries: BTreeMap::new(),
        })
    }

    /// プログラムの写しを持つ VM を作る。`const` の表などを読むたびに参照カウントが動くので、1つの `Program` を
    /// 複数のスレッドで使うと、その取り合いで遅くなる(yomi 0.5.0)。写しを作れなければ元のものを共有する。
    fn with_copy(program: &Arc<Program>, registry: &Arc<Registry>) -> Result<Self, VmError> {
        let copy = program
            .to_bytes(registry)
            .ok()
            .and_then(|bytes| Program::from_bytes(&bytes, registry).ok())
            .map_or_else(|| program.clone(), Arc::new);
        Worker::new(copy, registry)
    }

    fn call(&mut self, name: &str, args: Vec<Value>) -> Result<Value, VmError> {
        if let Some(entry) = self.entries.get(name) {
            return self.vm.call_fn_entry(entry, args);
        }
        let Some(entry) = self.program.fn_entry(name) else {
            // `EntryNotFound` を返す
            return self.vm.call_fn(name, args);
        };
        let result = self.vm.call_fn_entry(&entry, args);
        self.entries.insert(name.to_string(), entry);
        result
    }
}

impl fmt::Debug for Script {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Script").finish_non_exhaustive()
    }
}

impl Script {
    /// ソースをコンパイルする。`registry` にはイベントの型などを登録しておく。
    ///
    /// yomi の `rand`(まだ登録していなければ)と [`JumpPackage`] はここで足す。
    pub fn new(sources: &[Source], mut registry: Registry) -> Result<Self, Error> {
        if !registry.packages().any(|p| p.name == "rand") {
            registry.package::<yomi_std::rand::Rand>()?;
        }
        registry.package::<JumpPackage>()?;
        let (program, _warnings) =
            compile(sources, &registry, &CompileOptions::default()).map_err(Error::Compile)?;
        let (program, registry) = (Arc::new(program), Arc::new(registry));
        // VM を作れることをここで確かめる
        let mut slots: [Slot; SLOTS] = Default::default();
        slots[home()] = Slot(Mutex::new(Some(
            Worker::new(program.clone(), &registry).map_err(Error::Vm)?,
        )));
        Ok(Script {
            program,
            registry,
            slots,
        })
    }

    /// `fn` を呼んで値を返す。`fn` が無いとき・スクリプトの実行時エラーは `Err`。
    pub fn call(&self, name: &str, args: Vec<Value>) -> Result<Value, VmError> {
        let mut slot = self.free_slot();
        let worker = match &mut *slot {
            Some(w) => w,
            empty => empty.insert(Worker::with_copy(&self.program, &self.registry)?),
        };
        worker.call(name, args)
    }

    /// 自分の置き場から順に、空いているものを探す。全部使われていれば自分の置き場が空くのを待つ。
    fn free_slot(&self) -> MutexGuard<'_, Option<Worker>> {
        let home = home();
        for i in 0..SLOTS {
            let slot = &self.slots[(home + i) % SLOTS];
            match slot.0.try_lock() {
                Ok(guard) => return guard,
                Err(TryLockError::Poisoned(e)) => return slot.discard(e.into_inner()),
                Err(TryLockError::WouldBlock) => {}
            }
        }
        let slot = &self.slots[home];
        slot.0
            .lock()
            .unwrap_or_else(|e| slot.discard(e.into_inner()))
    }

    /// 初期状態を作る `fn 名前() -> 状態` を呼ぶ。
    ///
    /// # Panics
    /// `fn` が無いとき・実行時エラーになったとき。
    pub fn init<S>(&self, name: &str) -> State<S> {
        match self.call(name, Vec::new()) {
            Ok(value) => State::new(value),
            Err(e) => panic!("yomi の fn `{name}` が失敗しました: {e:?}"),
        }
    }

    /// ルールを1つ適用する。`fn 名前(s: 状態, 引数...) -> (状態, list<イベント>)` を呼び、`Outcome` にする。
    ///
    /// # Panics
    /// `fn` が無いとき・実行時エラーになったとき・戻り値の形が違うとき(ルールの誤りなので、`Fuzz` などで見つける)。
    pub fn apply<S, E: FromValue>(
        &self,
        name: &str,
        state: State<S>,
        args: Vec<Value>,
    ) -> omochabox::Outcome<State<S>, E> {
        let mut all = Vec::with_capacity(args.len() + 1);
        all.push(state.value);
        all.extend(args);
        let value = self
            .call(name, all)
            .unwrap_or_else(|e| panic!("yomi の fn `{name}` が失敗しました: {e:?}"));
        let Some((state, events)) = <(Value, Vec<Value>)>::from_value(&value) else {
            panic!(
                "yomi の fn `{name}` は (状態, list<イベント>) を返してください: {}",
                value.to_repl_text()
            )
        };
        let events = events
            .iter()
            .map(|v| {
                E::from_value(v).unwrap_or_else(|| {
                    panic!(
                        "yomi の fn `{name}` のイベントの型が違います: {}",
                        v.to_repl_text()
                    )
                })
            })
            .collect();
        omochabox::Outcome {
            state: State::new(state),
            events,
        }
    }
}

/// ルール集合ごとのスクリプトを返す。印の型(中身のない構造体)に実装する。
pub trait ScriptRules: 'static {
    /// このルール集合のスクリプト。
    fn script() -> &'static Script;

    /// `State::default()` で呼ぶ、初期状態を作る `fn` の名前。
    const INIT: &'static str = "main::init";
}

/// yomi の値のまま持つ状態。`S` はどのスクリプトの状態か(印の型)。
///
/// `Debug` は値の表記(`Value::to_repl_text`。yomi の仕様で決まった形)。状態ハッシュ(`sync::state_hash`)もこれを使う。
pub struct State<S> {
    value: Value,
    rules: PhantomData<fn() -> S>,
}

impl<S> State<S> {
    /// 値から作る。
    pub fn new(value: Value) -> Self {
        State {
            value,
            rules: PhantomData,
        }
    }

    /// yomi の値。
    pub fn value(&self) -> &Value {
        &self.value
    }

    /// yomi の値を取り出す。
    pub fn into_value(self) -> Value {
        self.value
    }

    /// 状態を Rust の型に読む(表示・不変条件の検査用。`#[derive(YomiType)]` した型)。型が違えば `None`。
    pub fn read<T: FromValue>(&self) -> Option<T> {
        T::from_value(&self.value)
    }

    /// フィールドを読む(状態が `struct` のとき)。
    pub fn field(&self, name: &str) -> Option<&Value> {
        match &self.value {
            Value::Struct(s) => s.get(name),
            _ => None,
        }
    }
}

impl<S> Clone for State<S> {
    fn clone(&self) -> Self {
        State::new(self.value.clone())
    }
}

impl<S> PartialEq for State<S> {
    fn eq(&self, other: &Self) -> bool {
        self.value == other.value
    }
}

impl<S> fmt::Debug for State<S> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.value.to_repl_text())
    }
}

impl<S: ScriptRules> Default for State<S> {
    fn default() -> Self {
        S::script().init(S::INIT)
    }
}
