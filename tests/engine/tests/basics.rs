use engine::*;

#[test]
fn config_defaults() {
    let c = Config::from_json("{}").unwrap();
    assert_eq!(
        (c.max_blocks, c.max_depth, c.protect_tool, c.gather_drops),
        (64, 32, true, true)
    );
    assert!((c.fatigue_per_block - 0.1).abs() < 1e-6);
    assert_eq!(c, Config::default());
}

#[test]
fn config_ignores_unknown_keys() {
    assert_eq!(
        Config::from_json(r#"{"x":1,"max_blocks":8}"#).unwrap().max_blocks,
        8
    );
}

#[test]
fn config_accepts_the_bounds() {
    let c = Config::from_json(
        r#"{"max_blocks":1024,"max_depth":128,"fatigue_per_block":40,"protect_tool":false,"gather_drops":false}"#,
    )
    .unwrap();
    assert_eq!((c.max_blocks, c.max_depth), (1024, 128));
    assert_eq!(c.fatigue_per_block, 40.0);
    assert!(!c.protect_tool && !c.gather_drops);
    assert_eq!(Config::from_json(r#"{"max_blocks":1,"max_depth":1,"fatigue_per_block":0}"#).unwrap().max_blocks, 1);
}

#[test]
fn config_rejects_out_of_range() {
    for bad in [
        r#"{"max_blocks":0}"#,
        r#"{"max_blocks":1025}"#,
        r#"{"max_blocks":1.5}"#,
        r#"{"max_depth":0}"#,
        r#"{"max_depth":129}"#,
        r#"{"fatigue_per_block":-0.1}"#,
        r#"{"fatigue_per_block":40.5}"#,
        r#"{"protect_tool":1}"#,
        r#"{"gather_drops":"oui"}"#,
        r#"{"max_blocks":"64"}"#,
        "not json",
        "[]",
    ] {
        assert!(Config::from_json(bad).is_err(), "{bad}");
    }
}

#[test]
fn yaw_matches_vanilla() {
    for (yaw, d) in [
        (0.0, Dir::South),
        (44.0, Dir::South),
        (46.0, Dir::West),
        (90.0, Dir::West),
        (180.0, Dir::North),
        (-90.0, Dir::East),
        (-180.0, Dir::North),
        (359.0, Dir::South),
        (-359.0, Dir::South),
    ] {
        assert_eq!(Dir::from_yaw(yaw), d, "{yaw}");
    }
}

#[test]
fn dir_ids_follow_vanilla() {
    for (id, d) in [
        (0, Dir::Down),
        (1, Dir::Up),
        (2, Dir::North),
        (3, Dir::South),
        (4, Dir::West),
        (5, Dir::East),
    ] {
        assert_eq!(Dir::from_id(id), Some(d));
        assert_eq!(d.id(), id);
    }
    assert_eq!(Dir::from_id(6), None);
}

#[test]
fn dir_vectors_and_normals() {
    assert_eq!(Dir::North.vector(), [0, 0, -1]);
    assert_eq!(Dir::South.vector(), [0, 0, 1]);
    assert_eq!(Dir::West.vector(), [-1, 0, 0]);
    assert_eq!(Dir::East.vector(), [1, 0, 0]);
    assert_eq!(Dir::Up.vector(), [0, 1, 0]);
    assert_eq!(Dir::Down.vector(), [0, -1, 0]);
    assert_eq!(Dir::North.opposite(), Dir::South);
    assert_eq!(Dir::Up.opposite(), Dir::Down);
    assert!(Dir::Up.is_vertical() && !Dir::East.is_vertical());
    assert_eq!(Dir::from_normal([0, 0, -1]), Some(Dir::North));
    assert_eq!(Dir::from_normal([0, 1, 0]), Some(Dir::Up));
    assert_eq!(Dir::from_normal([1, 1, 0]), None);
    assert_eq!(Dir::from_normal([0, 0, 0]), None);
}

#[test]
fn shape_cycle_loops() {
    assert_eq!(Shape::StairsDown.next(), Shape::Free);
    assert_eq!(Shape::Free.prev(), Shape::StairsDown);
    assert_eq!(Shape::Free.next(), Shape::Tunnel1x2);
    for id in 0..6 {
        let shape = Shape::from_id(id).unwrap();
        assert_eq!(shape.id(), id);
        assert_eq!(shape.next().prev(), shape);
    }
    assert_eq!(Shape::from_id(6), None);
}

#[test]
fn shape_names_are_lang_keys() {
    let keys = [
        (Shape::Free, "mine_for_horizon.shape.free"),
        (Shape::Tunnel1x2, "mine_for_horizon.shape.tunnel_1x2"),
        (Shape::Tunnel3x3, "mine_for_horizon.shape.tunnel_3x3"),
        (Shape::Square3x3, "mine_for_horizon.shape.square_3x3"),
        (Shape::StairsUp, "mine_for_horizon.shape.stairs_up"),
        (Shape::StairsDown, "mine_for_horizon.shape.stairs_down"),
    ];
    for (shape, key) in keys {
        assert_eq!(shape.name_key(), key);
    }
}

#[test]
fn state_round_trip() {
    let s = ClientState {
        active: true,
        shape: Shape::Tunnel3x3,
        face: Dir::North,
        facing: Dir::East,
    };
    assert_eq!(ClientState::decode(&s.encode()), Some(s));
}

#[test]
fn state_rejects_bad_bytes() {
    for bad in [
        &[][..],
        &[1, 0, 0][..],
        &[2, 0, 0, 2][..],
        &[1, 6, 0, 2][..],
        &[1, 0, 6, 2][..],
        &[1, 0, 0, 0][..],
        &[1, 0, 0, 1][..],
        &[1, 0, 0, 2, 9][..],
    ] {
        assert_eq!(ClientState::decode(bad), None, "{bad:?}");
    }
}

#[test]
fn tool_protection_reserves_the_target() {
    assert!(!tool_must_stop(250, 245, 1)); // reste 5
    assert!(!tool_must_stop(250, 247, 1)); // reste 3
    assert!(tool_must_stop(250, 248, 1)); // reste 2
    assert!(tool_must_stop(250, 249, 1)); // reste 1
    assert!(!tool_must_stop(0, 0, 0)); // pas de durabilité
    assert!(!tool_must_stop(250, 249, 0)); // ne s'use pas sur les blocs
    assert!(tool_must_stop(250, 246, 2)); // épée : reste 4
    assert!(!tool_must_stop(250, 245, 2)); // épée : reste 5
}

#[test]
fn fatigue_subtracts_what_the_game_adds() {
    let c = Config::default();
    assert!((extra_fatigue(&c) - 0.095).abs() < 1e-6);
    assert_eq!(
        extra_fatigue(&Config {
            fatigue_per_block: 0.0,
            ..c
        }),
        0.0
    );
}

#[test]
fn blocks_label_is_a_message() {
    let shape = |key: &str| MsgArg::Key(key.to_string());
    assert_eq!(
        blocks_label(Shape::Tunnel3x3, Some(9)),
        Msg {
            key: "mine_for_horizon.hud.many",
            args: vec![shape("mine_for_horizon.shape.tunnel_3x3"), MsgArg::Count(9)],
        }
    );
    assert_eq!(
        blocks_label(Shape::Free, Some(1)),
        Msg {
            key: "mine_for_horizon.hud.one",
            args: vec![shape("mine_for_horizon.shape.free")],
        }
    );
    assert_eq!(
        blocks_label(Shape::Free, Some(0)),
        Msg {
            key: "mine_for_horizon.hud.many",
            args: vec![shape("mine_for_horizon.shape.free"), MsgArg::Count(0)],
        }
    );
    // Sans bloc valide visé : le nom de la forme seul.
    assert_eq!(
        blocks_label(Shape::StairsUp, None),
        Msg {
            key: "mine_for_horizon.shape.stairs_up",
            args: vec![],
        }
    );
}

#[test]
fn config_errors_are_messages() {
    let error = |text: &str| Config::from_json(text).unwrap_err();
    let name = |key: &str| MsgArg::Text(key.to_string());
    let unreadable = error("not json");
    assert_eq!(unreadable.key, "mine_for_horizon.config.unreadable");
    assert!(matches!(unreadable.args.as_slice(), [MsgArg::Text(why)] if !why.is_empty()));
    assert_eq!(
        error("[]"),
        Msg {
            key: "mine_for_horizon.config.not_object",
            args: vec![],
        }
    );
    assert_eq!(
        error(r#"{"max_blocks":0}"#),
        Msg {
            key: "mine_for_horizon.config.integer",
            args: vec![name("max_blocks"), MsgArg::Count(1), MsgArg::Count(1024)],
        }
    );
    assert_eq!(
        error(r#"{"max_depth":129}"#),
        Msg {
            key: "mine_for_horizon.config.integer",
            args: vec![name("max_depth"), MsgArg::Count(1), MsgArg::Count(128)],
        }
    );
    assert_eq!(
        error(r#"{"fatigue_per_block":41}"#),
        Msg {
            key: "mine_for_horizon.config.number",
            args: vec![name("fatigue_per_block"), MsgArg::Count(0), MsgArg::Count(40)],
        }
    );
    for key in ["protect_tool", "gather_drops"] {
        assert_eq!(
            error(&format!(r#"{{"{key}":1}}"#)),
            Msg {
                key: "mine_for_horizon.config.boolean",
                args: vec![name(key)],
            }
        );
    }
}

#[test]
fn default_config_file_is_the_defaults() {
    assert_eq!(Config::from_json(DEFAULT_CONFIG_JSON).unwrap(), Config::default());
}

#[test]
fn wheel_gathers_fractional_steps() {
    let mut wheel = Wheel::default();
    for _ in 0..9 {
        assert_eq!(wheel.push(0.1), 0);
    }
    assert_eq!(wheel.push(0.2), 1);
    assert_eq!(wheel.push(1.0), 1);
    assert_eq!(wheel.push(3.0), 3);
    assert_eq!(wheel.push(-2.0), -2);
}

#[test]
fn wheel_forgets_when_the_direction_changes() {
    let mut wheel = Wheel::default();
    assert_eq!(wheel.push(0.9), 0);
    assert_eq!(wheel.push(-0.5), 0);
    assert_eq!(wheel.push(-0.5), -1);
    assert_eq!(wheel.push(0.0), 0);
}

fn rule(blocks: &[&str], correct: Option<bool>) -> ToolRule {
    ToolRule {
        blocks: blocks.iter().map(|b| (*b).to_owned()).collect(),
        correct_for_drops: correct,
    }
}

/// Une pioche en fer de vanilla : d'abord les blocs trop durs pour elle, puis tout ce qui se mine à la pioche.
fn iron_pickaxe() -> Vec<ToolRule> {
    vec![
        rule(&["#minecraft:incorrect_for_iron_tool"], Some(false)),
        rule(&["#minecraft:mineable/pickaxe"], Some(true)),
    ]
}

#[test]
fn le_bon_outil_suit_la_premiere_regle_qui_decide() {
    let stone = |b: &str| b == "#minecraft:mineable/pickaxe" || b == "minecraft:stone";
    let obsidian = |b: &str| b == "#minecraft:mineable/pickaxe" || b == "#minecraft:incorrect_for_iron_tool";
    let dirt = |b: &str| b == "minecraft:dirt";
    assert!(correct_for_drops(&iron_pickaxe(), stone));
    assert!(!correct_for_drops(&iron_pickaxe(), obsidian));
    assert!(!correct_for_drops(&iron_pickaxe(), dirt));
    assert!(!correct_for_drops(&[], stone));
}

#[test]
fn une_regle_sans_avis_sur_le_butin_ne_decide_pas() {
    let rules = vec![
        rule(&["minecraft:cobweb"], None),
        rule(&["minecraft:cobweb"], Some(true)),
    ];
    assert!(correct_for_drops(&rules, |b| b == "minecraft:cobweb"));
}

#[test]
fn recoltable_en_creatif_sans_outil_ou_avec_le_bon() {
    assert!(harvestable(true, true, false));
    assert!(harvestable(false, false, false));
    assert!(harvestable(false, true, true));
    assert!(!harvestable(false, true, false));
}

#[test]
fn une_baguette_de_wands_for_horizon_se_reconnait_a_son_espace_de_noms() {
    assert!(wand_in_hand("wands_for_horizon:diamond_wand"));
    assert!(wand_in_hand("wands_for_horizon:stone_wand"));
    assert!(wand_in_hand("wands_for_horizon:unbreakable_wand"));
    assert!(!wand_in_hand("builderswand:diamond_wand"));
    assert!(!wand_in_hand("minecraft:diamond_pickaxe"));
    assert!(!wand_in_hand("minecraft:stick"));
    assert!(!wand_in_hand("wands_for_horizonx:diamond_wand"));
    assert!(!wand_in_hand("wands_for_horizon"));
    assert!(!wand_in_hand(""));
}

#[test]
fn le_mod_porte_l_id_et_le_fichier_de_mine_for_horizon() {
    assert_eq!(ID, "mine_for_horizon");
    assert_eq!(CONFIG_FILE, "config/mine_for_horizon.json");
}

#[test]
fn la_configuration_se_lit_par_un_chemin_du_mod_depuis_le_dossier_config() {
    // `ConfigPath` part du dossier `config/` et ne laisse au mod que `<id>.json` : un chemin qui commence par
    // `config/` n'est pas au mod, le serveur ne pourrait ni lire ni créer le fichier.
    assert_eq!(CONFIG_PATH, "mine_for_horizon.json");
    assert_eq!(CONFIG_FILE, format!("config/{CONFIG_PATH}"));
    assert!(CONFIG_PATH.starts_with(ID));
}
