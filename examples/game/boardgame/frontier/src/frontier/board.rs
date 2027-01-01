//! 盤: タイル・頂点・辺の識別子(K-50)、地形と数字(10 章)、市場、盤の生成(K-41)。

use std::collections::BTreeMap;
use std::sync::OnceLock;

use omochabox::Rng;

use super::bundle::Resource;

/// タイルの数。
pub const HEXES: usize = 19;
/// 頂点の数。
pub const VERTICES: usize = 54;
/// 辺の数。
pub const EDGES: usize = 72;

// ---------------------------------------------------------------------------
// 地形・市場
// ---------------------------------------------------------------------------

/// 地形。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Terrain {
    /// 塩田(塩)
    SaltPan,
    /// 香木林(香料)
    Grove,
    /// 機織り村(布)
    Weavers,
    /// オアシス(水)
    Oasis,
    /// 銅山(銅)
    Mine,
    /// 砂丘(生産しない)
    Dunes,
}

impl Terrain {
    /// 産む資源(砂丘は `None`)。
    pub fn resource(self) -> Option<Resource> {
        match self {
            Terrain::SaltPan => Some(Resource::Salt),
            Terrain::Grove => Some(Resource::Spice),
            Terrain::Weavers => Some(Resource::Cloth),
            Terrain::Oasis => Some(Resource::Water),
            Terrain::Mine => Some(Resource::Copper),
            Terrain::Dunes => None,
        }
    }
}

/// 市場。
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Market {
    /// どの資源でも 3:1
    Any,
    /// その資源だけ 2:1
    Only(Resource),
}

// ---------------------------------------------------------------------------
// 識別子(`h5` / `v12` / `e30`)
// ---------------------------------------------------------------------------

macro_rules! place_id {
    ($name:ident, $prefix:literal, $count:expr, $what:literal, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, omochabox::Arg)]
        // 範囲の外(`v99`)も読み、ルールが「不明な頂点」として無視する(SPEC)。上限は付けない
        #[arg(prefix = $prefix, min = 1, what = $what)]
        pub struct $name(pub u32);

        impl $name {
            /// 0 始まりの添字から作る。
            pub fn from_index(index: usize) -> $name {
                $name(index as u32 + 1)
            }

            /// 0 始まりの添字(範囲の外なら `None`)。
            pub fn index(self) -> Option<usize> {
                let n = self.0 as usize;
                (1..=$count).contains(&n).then(|| n - 1)
            }
        }
    };
}

place_id!(HexId, "h", HEXES, "タイル", "タイル `h1`〜`h19`。");
place_id!(VertexId, "v", VERTICES, "頂点", "頂点 `v1`〜`v54`。");
place_id!(EdgeId, "e", EDGES, "辺", "辺 `e1`〜`e72`。");

// ---------------------------------------------------------------------------
// 盤の形(K-50)
// ---------------------------------------------------------------------------

/// 盤の形(頂点・辺・タイルのつながり)。地形によらず同じ。
#[derive(Debug)]
pub struct Geometry {
    /// タイルの軸座標 (q, r)
    pub axial: [(i32, i32); HEXES],
    /// タイルの角の頂点(北から時計回り。0 始まりの添字)
    pub corners: [[usize; 6]; HEXES],
    /// 辺の端の頂点(小さい添字, 大きい添字)
    pub ends: [(usize, usize); EDGES],
    /// 頂点に接するタイル(添字の昇順)
    pub vertex_hexes: Vec<Vec<usize>>,
    /// 頂点に接する辺(添字の昇順)
    pub vertex_edges: Vec<Vec<usize>>,
    /// 頂点と辺でつながる隣の頂点(添字の昇順)
    pub neighbors: Vec<Vec<usize>>,
    /// 頂点の格子座標 (Y, X)
    pub vertex_xy: Vec<(i32, i32)>,
}

/// とがった上の六角形の角の、中心からの格子座標 (dX, dY)(北から時計回り)。
const CORNERS: [(i32, i32); 6] = [(0, -2), (1, -1), (1, 1), (0, 2), (-1, 1), (-1, -1)];

fn build_geometry() -> Geometry {
    // タイル: 中心の (Y, X) の昇順
    let mut tiles: Vec<(i32, i32, i32, i32)> = Vec::new(); // (Y, X, q, r)
    for r in -2..=2 {
        for q in -2..=2 {
            if (-2..=2).contains(&(q + r)) {
                tiles.push((3 * r, 2 * q + r, q, r));
            }
        }
    }
    tiles.sort();
    // 頂点: 角の (Y, X) の重なりを除いて昇順
    let mut points: BTreeMap<(i32, i32), usize> = BTreeMap::new();
    for &(y, x, _, _) in &tiles {
        for (dx, dy) in CORNERS {
            points.insert((y + dy, x + dx), 0);
        }
    }
    let vertex_xy: Vec<(i32, i32)> = points.keys().copied().collect();
    for (i, v) in points.values_mut().enumerate() {
        *v = i;
    }
    let mut axial = [(0, 0); HEXES];
    let mut corners = [[0usize; 6]; HEXES];
    for (h, &(y, x, q, r)) in tiles.iter().enumerate() {
        axial[h] = (q, r);
        for (k, (dx, dy)) in CORNERS.iter().enumerate() {
            corners[h][k] = points[&(y + dy, x + dx)];
        }
    }
    // 辺: 各タイルの隣り合う角の組を (小さい番号, 大きい番号) の昇順
    let mut pairs: Vec<(usize, usize)> = Vec::new();
    for c in &corners {
        for k in 0..6 {
            let (a, b) = (c[k], c[(k + 1) % 6]);
            pairs.push((a.min(b), a.max(b)));
        }
    }
    pairs.sort_unstable();
    pairs.dedup();
    assert_eq!(pairs.len(), EDGES, "K-50: 辺の数");
    assert_eq!(vertex_xy.len(), VERTICES, "K-50: 頂点の数");
    let mut ends = [(0, 0); EDGES];
    ends.copy_from_slice(&pairs);

    let mut vertex_hexes = vec![Vec::new(); VERTICES];
    for (h, c) in corners.iter().enumerate() {
        for &v in c {
            vertex_hexes[v].push(h);
        }
    }
    let mut vertex_edges = vec![Vec::new(); VERTICES];
    let mut neighbors = vec![Vec::new(); VERTICES];
    for (e, &(a, b)) in ends.iter().enumerate() {
        vertex_edges[a].push(e);
        vertex_edges[b].push(e);
        neighbors[a].push(b);
        neighbors[b].push(a);
    }
    for n in &mut neighbors {
        n.sort_unstable();
    }
    Geometry {
        axial,
        corners,
        ends,
        vertex_hexes,
        vertex_edges,
        neighbors,
        vertex_xy,
    }
}

/// 盤の形(1 回だけ作る。地形によらないので全ての卓で共有する)。
pub fn geometry() -> &'static Geometry {
    static GEOMETRY: OnceLock<Geometry> = OnceLock::new();
    GEOMETRY.get_or_init(build_geometry)
}

/// 2 つの頂点を結ぶ辺(なければ `None`)。
pub fn edge_between(a: VertexId, b: VertexId) -> Option<EdgeId> {
    let (a, b) = (a.index()?, b.index()?);
    let key = (a.min(b), a.max(b));
    geometry()
        .ends
        .iter()
        .position(|&e| e == key)
        .map(EdgeId::from_index)
}

// ---------------------------------------------------------------------------
// 盤(地形・数字・市場)
// ---------------------------------------------------------------------------

/// 決まった盤の地形(h1 から。10 章)。
pub const FIXED_TERRAIN: [Terrain; HEXES] = {
    use Terrain::*;
    [
        Mine, Weavers, SaltPan, Oasis, Grove, Weavers, Grove, Oasis, SaltPan, Dunes, Mine, SaltPan,
        SaltPan, Mine, Oasis, Weavers, Grove, Oasis, Grove,
    ]
};

/// 決まった盤の数字(h1 から砂丘を飛ばした順。10 章)。
pub const FIXED_NUMBERS: [u8; HEXES - 1] =
    [10, 3, 9, 12, 6, 4, 10, 9, 11, 5, 8, 8, 5, 4, 9, 5, 6, 2];

/// 市場の位置と種類(10 章。`layout` によらず同じ)。
pub const MARKETS: [(EdgeId, Market); 8] = [
    (EdgeId(1), Market::Only(Resource::Copper)),
    (EdgeId(5), Market::Only(Resource::Salt)),
    (EdgeId(23), Market::Any),
    (EdgeId(49), Market::Only(Resource::Spice)),
    (EdgeId(72), Market::Only(Resource::Cloth)),
    (EdgeId(68), Market::Any),
    (EdgeId(55), Market::Only(Resource::Water)),
    (EdgeId(24), Market::Any),
];

/// 盤の生成(K-41)の乱数の系統をずらす値。
pub const BOARD_SEED_MIX: u64 = 0x9E37_79B9_7F4A_7C15;

/// 盤: 19 のタイル(地形と数字)と 8 つの市場。作った後は変わらない。
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    /// タイルごとの地形
    pub terrain: [Terrain; HEXES],
    /// タイルごとの数字(砂丘は 0)
    pub number: [u8; HEXES],
    /// 市場(辺と種類)
    pub markets: [(EdgeId, Market); 8],
}

impl Board {
    /// 地形の並びと数字の並び(砂丘を飛ばした順)から作る。
    fn from_lists(terrain: [Terrain; HEXES], numbers: &[u8]) -> Board {
        let mut number = [0u8; HEXES];
        let mut next = numbers.iter();
        for (h, t) in terrain.iter().enumerate() {
            if *t != Terrain::Dunes {
                number[h] = *next.next().unwrap_or(&0);
            }
        }
        Board {
            terrain,
            number,
            markets: MARKETS,
        }
    }

    /// 決まった盤(10 章)。
    pub fn fixed() -> Board {
        Board::from_lists(FIXED_TERRAIN, &FIXED_NUMBERS)
    }

    /// 無作為な盤(K-41)。乱数は `seed ^ BOARD_SEED_MIX` の別の系統で、状態に持たない。
    pub fn random(seed: u64) -> Board {
        let mut g = Rng::new(seed ^ BOARD_SEED_MIX);
        let mut terrain = FIXED_TERRAIN;
        g.shuffle(&mut terrain);
        let mut numbers = FIXED_NUMBERS;
        g.shuffle(&mut numbers);
        Board::from_lists(terrain, &numbers)
    }

    /// 砂丘のタイル(砂嵐の初期位置)。
    pub fn dunes(&self) -> HexId {
        let h = self
            .terrain
            .iter()
            .position(|t| *t == Terrain::Dunes)
            .unwrap_or(0);
        HexId::from_index(h)
    }

    /// 頂点に付く市場(なければ `None`)。
    pub fn market_at(&self, vertex: usize) -> Option<Market> {
        let g = geometry();
        self.markets.iter().find_map(|(e, p)| {
            let (a, b) = g.ends[e.index()?];
            (a == vertex || b == vertex).then_some(*p)
        })
    }
}
