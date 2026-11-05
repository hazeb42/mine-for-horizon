use engine::*;
use std::collections::{HashMap, HashSet};

struct Grid(HashMap<Pos, BlockInfo>);

impl BlockView for Grid {
    fn block(&self, p: Pos) -> Option<BlockInfo> {
        self.0.get(&p).cloned()
    }
}

fn solid(group: &str) -> BlockInfo {
    BlockInfo {
        selectable: true,
        group: group.to_owned(),
    }
}

fn protected(group: &str) -> BlockInfo {
    BlockInfo {
        selectable: false,
        group: group.to_owned(),
    }
}

fn grid(cells: &[(Pos, BlockInfo)]) -> Grid {
    Grid(cells.iter().cloned().collect())
}

/// Un grand cube de pierre autour de l'origine.
fn rock() -> Grid {
    let mut cells = HashMap::new();
    for x in -40..=40 {
        for y in -40..=40 {
            for z in -40..=40 {
                cells.insert([x, y, z], solid("stone"));
            }
        }
    }
    Grid(cells)
}

fn req(shape: Shape, origin: Pos, face: Dir, facing: Dir, feet_y: i32) -> Request {
    Request {
        origin,
        face,
        facing,
        feet_y,
        shape,
    }
}

fn depth(max_depth: u32) -> Config {
    Config {
        max_depth,
        ..Config::default()
    }
}

fn set(cells: &[Pos]) -> HashSet<Pos> {
    cells.iter().copied().collect()
}

const O: Pos = [0, 0, 0];

#[test]
fn free_follows_diagonals() {
    let g = grid(&[(O, solid("iron")), ([1, 1, 1], solid("iron"))]);
    let p = plan(&g, &req(Shape::Free, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(set(&p), set(&[O, [1, 1, 1]]));
}

#[test]
fn free_stays_in_group() {
    let g = grid(&[(O, solid("iron")), ([1, 0, 0], solid("stone")), ([0, 1, 0], solid("iron"))]);
    let p = plan(&g, &req(Shape::Free, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(set(&p), set(&[O, [0, 1, 0]]));
}

#[test]
fn free_stops_at_limit() {
    let mut cells = Vec::new();
    for x in 0..100 {
        cells.push(([x, 0, 0], solid("stone")));
    }
    let p = plan(&grid(&cells), &req(Shape::Free, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p.len(), 64);
    assert_eq!(p[0], O);
    assert_eq!(set(&p).len(), 64);
}

#[test]
fn free_is_nearest_first() {
    let mut cells = Vec::new();
    for x in 0..10 {
        cells.push(([x, 0, 0], solid("stone")));
    }
    let cfg = Config {
        max_blocks: 3,
        ..Config::default()
    };
    let p = plan(&grid(&cells), &req(Shape::Free, O, Dir::North, Dir::North, 0), &cfg);
    assert_eq!(p, vec![[0, 0, 0], [1, 0, 0], [2, 0, 0]]);
}

#[test]
fn free_does_not_cross_unselectable_blocks() {
    let g = grid(&[
        (O, solid("stone")),
        ([1, 0, 0], protected("stone")),
        ([2, 0, 0], solid("stone")),
    ]);
    let p = plan(&g, &req(Shape::Free, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p, vec![O]);
}

#[test]
fn origin_not_selectable() {
    let g = grid(&[(O, protected("chest")), ([1, 0, 0], solid("chest"))]);
    for shape in [Shape::Free, Shape::Tunnel3x3, Shape::StairsUp] {
        assert_eq!(plan(&g, &req(shape, O, Dir::North, Dir::North, 0), &Config::default()), vec![O]);
    }
}

#[test]
fn origin_unloaded() {
    let g = grid(&[([1, 0, 0], solid("stone"))]);
    let p = plan(&g, &req(Shape::Tunnel3x3, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p, vec![O]);
}

#[test]
fn tunnel_1x2_feet_level() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, 0), &depth(2));
    assert_eq!(set(&p), set(&[O, [0, 1, 0], [0, 0, 1], [0, 1, 1]]));
    assert_eq!(p[0], O);
}

#[test]
fn tunnel_1x2_head_level() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, -1), &depth(1));
    assert_eq!(set(&p), set(&[O, [0, -1, 0]]));
}

#[test]
fn tunnel_1x2_above_head_goes_down_too() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, -2), &depth(1));
    assert_eq!(set(&p), set(&[O, [0, -1, 0]]));
}

#[test]
fn tunnel_1x2_below_feet_goes_up() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, 3), &depth(1));
    assert_eq!(set(&p), set(&[O, [0, 1, 0]]));
}

#[test]
fn tunnel_1x2_vertical() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::Up, Dir::East, 0), &depth(2));
    assert_eq!(set(&p), set(&[O, [1, 0, 0], [0, -1, 0], [1, -1, 0]]));
}

#[test]
fn tunnel_3x3_horizontal() {
    let p = plan(&rock(), &req(Shape::Tunnel3x3, O, Dir::West, Dir::East, 0), &depth(1));
    let mut expected = Vec::new();
    for y in -1..=1 {
        for z in -1..=1 {
            expected.push([0, y, z]);
        }
    }
    assert_eq!(set(&p), set(&expected));
    assert_eq!(p[0], O);
}

#[test]
fn tunnel_3x3_vertical() {
    let p = plan(&rock(), &req(Shape::Tunnel3x3, O, Dir::Down, Dir::North, 0), &depth(1));
    let mut expected = Vec::new();
    for x in -1..=1 {
        for z in -1..=1 {
            expected.push([x, 0, z]);
        }
    }
    assert_eq!(set(&p), set(&expected));
}

#[test]
fn tunnel_3x3_default_length() {
    let p = plan(&rock(), &req(Shape::Tunnel3x3, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p.len(), 64);
    let full_layers = (0..7).filter(|&z| p.iter().filter(|c| c[2] == z).count() == 9).count();
    assert_eq!(full_layers, 7);
    assert_eq!(p.iter().filter(|c| c[2] == 7).count(), 1);
}

#[test]
fn tunnel_1x2_default_length() {
    let p = plan(&rock(), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p.len(), 64);
    assert_eq!(p.iter().map(|c| c[2]).max(), Some(31));
}

#[test]
fn square_is_one_layer() {
    let p = plan(&rock(), &req(Shape::Square3x3, O, Dir::North, Dir::North, 0), &Config::default());
    assert_eq!(p.len(), 9);
    assert!(p.iter().all(|c| c[2] == 0));
}

#[test]
fn stairs_up_cells() {
    let p = plan(&rock(), &req(Shape::StairsUp, O, Dir::South, Dir::North, 0), &depth(2));
    assert_eq!(
        set(&p),
        set(&[O, [0, 1, 0], [0, 2, 0], [0, 1, -1], [0, 2, -1], [0, 3, -1]])
    );
}

#[test]
fn stairs_down_cells() {
    let p = plan(&rock(), &req(Shape::StairsDown, O, Dir::South, Dir::North, 0), &depth(2));
    assert_eq!(
        set(&p),
        set(&[O, [0, 1, 0], [0, 2, 0], [0, -1, -1], [0, 0, -1], [0, 1, -1]])
    );
}

#[test]
fn stairs_default_steps() {
    let p = plan(&rock(), &req(Shape::StairsUp, O, Dir::South, Dir::East, 0), &Config::default());
    assert_eq!(p.len(), 64);
    let full = (0..21).filter(|&x| p.iter().filter(|c| c[0] == x).count() == 3).count();
    assert_eq!(full, 21);
    assert_eq!(p.iter().filter(|c| c[0] == 21).count(), 1);
}

#[test]
fn air_does_not_count() {
    let mut g = rock();
    // La couche 1 du tunnel est de l'air (non sélectionnable).
    g.0.insert([0, 0, 1], protected("air"));
    g.0.insert([0, 1, 1], protected("air"));
    let cfg = Config {
        max_blocks: 4,
        max_depth: 32,
        ..Config::default()
    };
    let p = plan(&g, &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, 0), &cfg);
    assert_eq!(set(&p), set(&[O, [0, 1, 0], [0, 0, 2], [0, 1, 2]]));
}

#[test]
fn depth_caps_a_tunnel_through_air() {
    let mut cells = vec![(O, solid("stone")), ([0, 1, 0], solid("stone"))];
    cells.push(([0, 0, 5], solid("stone")));
    let p = plan(&grid(&cells), &req(Shape::Tunnel1x2, O, Dir::North, Dir::North, 0), &depth(3));
    assert_eq!(set(&p), set(&[O, [0, 1, 0]]));
}

#[test]
fn no_duplicates_any_shape() {
    let g = rock();
    let shapes = [
        Shape::Free,
        Shape::Tunnel1x2,
        Shape::Tunnel3x3,
        Shape::Square3x3,
        Shape::StairsUp,
        Shape::StairsDown,
    ];
    let dirs = [Dir::Down, Dir::Up, Dir::North, Dir::South, Dir::West, Dir::East];
    let horizontal = [Dir::North, Dir::South, Dir::West, Dir::East];
    for shape in shapes {
        for face in dirs {
            for facing in horizontal {
                let p = plan(&g, &req(shape, O, face, facing, 0), &Config::default());
                assert_eq!(p[0], O, "{shape:?} {face:?} {facing:?}");
                assert_eq!(set(&p).len(), p.len(), "{shape:?} {face:?} {facing:?}");
                assert!(p.len() <= 64);
            }
        }
    }
}

#[test]
fn silhouette_one_block() {
    assert_eq!(silhouette(&[O]).len(), 12);
}

#[test]
fn silhouette_two_adjacent() {
    let edges = silhouette(&[O, [1, 0, 0]]);
    assert_eq!(edges.len(), 16);
    // Les 4 arêtes de la face commune disparaissent.
    assert!(!edges.contains(&Edge([1, 0, 0], [1, 1, 0])));
    // Une arête longue reste, en deux segments.
    assert!(edges.contains(&Edge([0, 0, 0], [1, 0, 0])));
    assert!(edges.contains(&Edge([1, 0, 0], [2, 0, 0])));
}

#[test]
fn silhouette_two_diagonal() {
    let edges = silhouette(&[O, [1, 1, 0]]);
    assert_eq!(edges.len(), 23);
    assert!(edges.contains(&Edge([1, 1, 0], [1, 1, 1])));
}

#[test]
fn silhouette_full_cube() {
    let mut blocks = Vec::new();
    for x in 0..3 {
        for y in 0..3 {
            for z in 0..3 {
                blocks.push([x, y, z]);
            }
        }
    }
    assert_eq!(silhouette(&blocks).len(), 36);
}

#[test]
fn silhouette_edges_are_ordered_and_sorted() {
    let edges = silhouette(&[O, [1, 1, 0], [5, 0, 0]]);
    let mut sorted = edges.clone();
    sorted.sort();
    assert_eq!(edges, sorted);
    assert!(edges.iter().all(|Edge(a, b)| a < b));
}
