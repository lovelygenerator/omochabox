//! `Wire` の BTreeMap / BTreeSet / 配列。

use omochabox::Wire;
use std::collections::{BTreeMap, BTreeSet};

#[test]
fn 順序つきの表は要素数とキーの昇順の組で往復する() {
    let mut m = BTreeMap::new();
    m.insert(3u32, "c".to_string());
    m.insert(1u32, "a b".to_string());
    let line = m.to_line();
    assert_eq!(line, "2 1 \"a b\" 3 c");
    assert_eq!(BTreeMap::<u32, String>::from_line(&line).unwrap(), m);
}

#[test]
fn 順序つきの集合は要素数と昇順の要素で往復する() {
    let s: BTreeSet<(u16, u16)> = [(2, 1), (0, 5)].into_iter().collect();
    let line = s.to_line();
    assert_eq!(line, "2 0 5 2 1");
    assert_eq!(BTreeSet::<(u16, u16)>::from_line(&line).unwrap(), s);
}

#[test]
fn 配列は長さを書かずに要素だけで往復する() {
    let a = [Some(1u8), None, Some(3)];
    let line = a.to_line();
    assert_eq!(line, "some 1 none some 3");
    assert_eq!(<[Option<u8>; 3]>::from_line(&line).unwrap(), a);
    assert!(<[u8; 3]>::from_line("1 2").is_err());
}
