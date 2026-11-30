// Les deux langues. Tout texte vu par le joueur passe par une clé de langue : les deux fichiers de langue ont les mêmes
// clés, le code n'en émet aucune qui leur manque, et les mots français sont ceux d'avant.
use engine::*;
use std::collections::BTreeMap;

const LANG: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/assets/mine_for_horizon/lang");
const SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../mod/src");

/// Un fichier de langue : un objet JSON plat, de chaînes à chaînes. Le lecteur refuse tout ce qu'il ne connaît pas (une
/// clé en double, une échappation autre que `\"` et `\\`) : le jeu, lui, garderait la dernière clé sans rien dire.
fn load(file: &str) -> BTreeMap<String, String> {
    let text = std::fs::read_to_string(format!("{LANG}/{file}")).unwrap_or_else(|e| panic!("{file} : {e}"));
    let mut chars = text.chars().peekable();
    let skip_space = |chars: &mut std::iter::Peekable<std::str::Chars>| {
        while chars.peek().is_some_and(|c| c.is_whitespace()) {
            chars.next();
        }
    };
    let string = |chars: &mut std::iter::Peekable<std::str::Chars>| -> String {
        assert_eq!(chars.next(), Some('"'), "{file} : une chaîne était attendue");
        let mut out = String::new();
        loop {
            match chars.next().unwrap_or_else(|| panic!("{file} : chaîne non fermée")) {
                '"' => return out,
                '\\' => match chars.next() {
                    Some(c @ ('"' | '\\')) => out.push(c),
                    other => panic!("{file} : échappation non gérée : {other:?}"),
                },
                c => out.push(c),
            }
        }
    };
    let mut map = BTreeMap::new();
    skip_space(&mut chars);
    assert_eq!(chars.next(), Some('{'), "{file} : un objet JSON était attendu");
    loop {
        skip_space(&mut chars);
        let key = string(&mut chars);
        skip_space(&mut chars);
        assert_eq!(chars.next(), Some(':'), "{file} : « : » attendu après {key}");
        skip_space(&mut chars);
        let value = string(&mut chars);
        assert!(map.insert(key.clone(), value).is_none(), "{file} : la clé {key} est en double");
        skip_space(&mut chars);
        match chars.next() {
            Some(',') => {}
            Some('}') => break,
            other => panic!("{file} : « , » ou « }} » attendu après {key}, trouvé {other:?}"),
        }
    }
    skip_space(&mut chars);
    assert_eq!(chars.next(), None, "{file} : du texte après l'objet");
    map
}

const SHAPES: [Shape; 6] = [
    Shape::Free,
    Shape::Tunnel1x2,
    Shape::Tunnel3x3,
    Shape::Square3x3,
    Shape::StairsUp,
    Shape::StairsDown,
];

/// Les clés de langue que le mod nomme lui-même : celles des messages du moteur (`KEYS` et les six formes), la
/// touche et sa catégorie (client.rs les enregistre).
fn code_keys() -> Vec<String> {
    let mut keys: Vec<String> = KEYS.iter().map(|k| k.to_string()).collect();
    keys.extend(SHAPES.map(|shape| shape.name_key().to_string()));
    keys.push(format!("key.{ID}.{KEY}"));
    keys.push(format!("key.categories.{ID}"));
    keys
}

#[test]
fn lang_keys_match() {
    let en = load("en_us.json");
    let fr = load("fr_fr.json");
    let only_en: Vec<_> = en.keys().filter(|k| !fr.contains_key(*k)).collect();
    let only_fr: Vec<_> = fr.keys().filter(|k| !en.contains_key(*k)).collect();
    assert!(only_en.is_empty(), "clés seulement en anglais : {only_en:?}");
    assert!(only_fr.is_empty(), "clés seulement en français : {only_fr:?}");
    for key in code_keys() {
        assert!(en.contains_key(&key), "le code émet {key}, absente des deux langues");
    }
    // Et rien de plus : une clé que le code n'émet pas est un reste.
    let code = code_keys();
    let unused: Vec<_> = en.keys().filter(|k| !code.contains(*k)).collect();
    assert!(unused.is_empty(), "clés que le code n'émet pas : {unused:?}");
    // Aucune valeur vide, et les mêmes `%s` des deux côtés : un argument de plus ou de moins s'afficherait de travers.
    for (key, value) in &en {
        assert!(!value.trim().is_empty(), "{key} est vide en anglais");
        assert!(!fr[key].trim().is_empty(), "{key} est vide en français");
        assert_eq!(value.matches("%s").count(), fr[key].matches("%s").count(), "{key} : pas les mêmes %s en anglais et en français");
        for text in [value, &fr[key]] {
            assert_eq!(text.matches('%').count(), text.matches("%s").count(), "{key} : un % qui n'est pas un %s");
        }
    }
}

/// Toute clé `mine_for_horizon.…` écrite entre guillemets dans le code du mod existe dans les deux langues : une faute
/// de frappe ou une clé oubliée dans `KEYS` s'y voit. `mine_for_horizon.json` est le fichier de configuration.
#[test]
fn keys_written_in_the_mod_exist() {
    let en = load("en_us.json");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(SRC).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_none_or(|e| e != "rs") {
            continue;
        }
        let source = std::fs::read_to_string(&path).unwrap();
        for part in source.split("\"mine_for_horizon.").skip(1) {
            let key: String = part.chars().take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '.').collect();
            if key != "json" {
                found.push((path.file_name().unwrap().to_string_lossy().to_string(), format!("mine_for_horizon.{key}")));
            }
        }
    }
    assert!(found.len() >= 14, "le code ne nomme presque aucune clé : {found:?}");
    for (file, key) in found {
        assert!(en.contains_key(&key), "{file} écrit {key}, absente de la langue");
    }
}

/// Toutes les valeurs françaises, octet pour octet : les mots d'avant.
const FRENCH: [(&str, &str); 16] = [
    ("mine_for_horizon.shape.free", "Libre"),
    ("mine_for_horizon.shape.tunnel_1x2", "Tunnel 1×2"),
    ("mine_for_horizon.shape.tunnel_3x3", "Tunnel 3×3"),
    ("mine_for_horizon.shape.square_3x3", "Carré 3×3"),
    ("mine_for_horizon.shape.stairs_up", "Escalier montant"),
    ("mine_for_horizon.shape.stairs_down", "Escalier descendant"),
    ("mine_for_horizon.hud.one", "%s · 1 bloc"),
    ("mine_for_horizon.hud.many", "%s · %s blocs"),
    ("mine_for_horizon.disabled", "Mine for Horizon désactivé : %s (%s)"),
    ("mine_for_horizon.config.unreadable", "JSON illisible : %s"),
    ("mine_for_horizon.config.not_object", "le fichier doit être un objet JSON"),
    ("mine_for_horizon.config.number", "%s doit être un nombre de %s à %s"),
    ("mine_for_horizon.config.integer", "%s doit être un entier de %s à %s"),
    ("mine_for_horizon.config.boolean", "%s doit être un booléen"),
    ("key.mine_for_horizon.activate", "Activer"),
    ("key.categories.mine_for_horizon", "Mine for Horizon"),
];

#[test]
fn fr_values_exact() {
    let fr = load("fr_fr.json");
    assert_eq!(fr.len(), FRENCH.len());
    for (key, expected) in FRENCH {
        let value = fr.get(key).unwrap_or_else(|| panic!("{key} manque en français"));
        assert_eq!(value.as_bytes(), expected.as_bytes(), "{key}");
    }
}

#[test]
fn en_values_exact() {
    let en = load("en_us.json");
    let expected = [
        ("mine_for_horizon.shape.free", "Free"),
        ("mine_for_horizon.shape.tunnel_1x2", "Tunnel 1×2"),
        ("mine_for_horizon.shape.tunnel_3x3", "Tunnel 3×3"),
        ("mine_for_horizon.shape.square_3x3", "Square 3×3"),
        ("mine_for_horizon.shape.stairs_up", "Stairs up"),
        ("mine_for_horizon.shape.stairs_down", "Stairs down"),
        ("mine_for_horizon.hud.one", "%s · 1 block"),
        ("mine_for_horizon.hud.many", "%s · %s blocks"),
        ("mine_for_horizon.disabled", "Mine for Horizon disabled: %s (%s)"),
        ("mine_for_horizon.config.unreadable", "unreadable JSON: %s"),
        ("mine_for_horizon.config.not_object", "the file must be a JSON object"),
        ("mine_for_horizon.config.number", "%s must be a number from %s to %s"),
        ("mine_for_horizon.config.integer", "%s must be an integer from %s to %s"),
        ("mine_for_horizon.config.boolean", "%s must be a boolean"),
        ("key.mine_for_horizon.activate", "Activate"),
        ("key.categories.mine_for_horizon", "Mine for Horizon"),
    ];
    assert_eq!(en.len(), expected.len());
    for (key, value) in expected {
        assert_eq!(en.get(key).map(String::as_str), Some(value), "{key}");
    }
}
