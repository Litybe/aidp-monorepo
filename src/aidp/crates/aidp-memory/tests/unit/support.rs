use crate::indexer::Indexer;
use crate::models::index_options::IndexOptions;
use crate::models::project_ref::ProjectRef;
use crate::store::MemoryStore;
use std::path::Path;

pub const PROJECT: &str = "fixture";

pub const GRAPH_JSON: &str = r#"{
 "nodes": [
  {"id":"pm","label":"PlayerMovement","source_file":"Assets/Scripts/PlayerMovement.cs","source_location":"L5"},
  {"id":"jump","label":"Jump","source_file":"Assets/Scripts/PlayerMovement.cs","source_location":"L14"},
  {"id":"dmg","label":"ApplyDamage","source_file":"Assets/Scripts/Health.cs","source_location":"L8"}
 ],
 "links": [
  {"source":"jump","target":"dmg","relation":"calls"}
 ]
}"#;

pub const PLAYER_CS: &str = "using UnityEngine;

public class PlayerMovement : MonoBehaviour
{
    public float jumpHeight = 3f;

    private void Update()
    {
        if (Input.GetButtonDown(\"Jump\")) Jump();
    }

    public void Jump()
    {
        Health.ApplyDamage(1);
    }
}
";

pub const HEALTH_CS: &str = "public static class Health
{
    public static int points = 3;

    public static void ApplyDamage(int amount)
    {
        points -= amount;
    }
}
";

pub fn write(root: &Path, relative: &str, content: &str) {
    let path = root.join(relative);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, content).unwrap();
}

pub fn fixture_project(root: &Path) -> ProjectRef {
    write(
        root,
        ".claude/BIBLE/03_heroine/capacites.md",
        "# Capacités de l'héroïne\n\n## Double saut\nL'héroïne peut effectuer un double saut après avoir quitté le sol.\n\n## Dash\nLe dash est une esquive rapide.\n",
    );
    write(
        root,
        "Docs/GameDesign/boss.md",
        "# Boss de la forêt\nLe gardien de la forêt attaque en trois phases.\n",
    );
    write(root, "Assets/Scripts/PlayerMovement.cs", PLAYER_CS);
    write(root, "Assets/Scripts/Health.cs", HEALTH_CS);
    write(
        root,
        "Library/Cache/junk.cs",
        "class Junk { void Nope() {} }",
    );
    write(root, "graphify-out/graph.json", GRAPH_JSON);
    write(root, "README.md", "# Fixture\nUn mini projet.\n");
    ProjectRef {
        key: PROJECT.to_string(),
        root: root.to_path_buf(),
    }
}

pub fn indexed_store(root: &Path) -> (MemoryStore, ProjectRef) {
    let project = fixture_project(root);
    let store = MemoryStore::open_in_memory().unwrap();
    Indexer::new(&store)
        .index(&project, &IndexOptions::default())
        .unwrap();
    (store, project)
}

pub const FAKE_MODEL: &str = "fake-model";
pub const FAKE_DIM: usize = 64;
const SYNONYMS: &[(&str, &str)] = &[("bondir", "saut"), ("sauter", "saut"), ("jump", "saut")];
const HASH_SEED: usize = 17;
const HASH_FACTOR: usize = 31;

/// Deterministic bag-of-words embedder: words hash into buckets, synonyms share a bucket.
pub struct HashEmbedder {
    pub id: String,
}

impl HashEmbedder {
    pub fn new(id: &str) -> Self {
        Self { id: id.to_string() }
    }

    fn vector(text: &str) -> Vec<f32> {
        let mut vector = vec![0.0_f32; FAKE_DIM];
        for word in text
            .to_lowercase()
            .split(|character: char| !character.is_alphanumeric())
            .filter(|word| !word.is_empty())
        {
            let canonical = SYNONYMS
                .iter()
                .find(|(alias, _)| *alias == word)
                .map_or(word, |(_, target)| *target);
            let bucket = canonical.bytes().fold(HASH_SEED, |acc, byte| {
                acc.wrapping_mul(HASH_FACTOR)
                    .wrapping_add(usize::from(byte))
            }) % FAKE_DIM;
            vector[bucket] += 1.0;
        }
        vector
    }
}

impl crate::embedder::Embedder for HashEmbedder {
    fn model_id(&self) -> &str {
        &self.id
    }

    fn dim(&self) -> usize {
        FAKE_DIM
    }

    fn embed(&self, texts: &[&str]) -> crate::error::Result<Vec<Vec<f32>>> {
        Ok(texts.iter().map(|text| Self::vector(text)).collect())
    }
}

pub const SCIP_UPDATE: &str = "scip-dotnet nuget . . Game/Player#Update().";
pub const SCIP_JUMP: &str = "scip-dotnet nuget . . Game/Player#Jump().";
pub const SCIP_PLAYER: &str = "scip-dotnet nuget . . Game/Player#";
pub const SCIP_ACTOR: &str = "scip-dotnet nuget . . Game/Actor#";
pub const SCIP_HEALTH: &str = "scip-dotnet nuget . . Game/Health#";
pub const SCIP_DAMAGEABLE: &str = "scip-dotnet nuget . . Game/IDamageable#";
pub const SCIP_APPLY: &str = "scip-dotnet nuget . . Game/Health#ApplyDamage().";
pub const SCIP_SIGNATURE: &str = "public void Jump()";

fn push_varint(out: &mut Vec<u8>, mut value: u64) {
    while value >= 0x80 {
        out.push((value & 0x7f) as u8 | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

fn number(field: u64, value: u64) -> Vec<u8> {
    let mut out = Vec::new();
    push_varint(&mut out, field << 3);
    push_varint(&mut out, value);
    out
}

fn message(field: u64, parts: &[Vec<u8>]) -> Vec<u8> {
    let body = parts.concat();
    let mut out = Vec::new();
    push_varint(&mut out, field << 3 | 2);
    push_varint(&mut out, body.len() as u64);
    out.extend(body);
    out
}

fn string(field: u64, value: &str) -> Vec<u8> {
    message(field, &[value.as_bytes().to_vec()])
}

fn packed(field: u64, values: &[u64]) -> Vec<u8> {
    let mut body = Vec::new();
    for value in values {
        push_varint(&mut body, *value);
    }
    message(field, &[body])
}

fn definition(symbol: &str, range: Vec<u8>, enclosing: Vec<u8>) -> Vec<u8> {
    message(2, &[range, string(2, symbol), number(3, 1), enclosing])
}

fn reference(symbol: &str, line: u64) -> Vec<u8> {
    message(2, &[packed(1, &[line, 0, 4]), string(2, symbol)])
}

fn information(symbol: &str, kind: u64, extra: &[Vec<u8>]) -> Vec<u8> {
    let mut parts = vec![string(1, symbol), number(5, kind)];
    parts.extend_from_slice(extra);
    message(3, &parts)
}

fn implementation(symbol: &str) -> Vec<u8> {
    message(4, &[string(1, symbol), number(3, 1)])
}

/// A `partial` class declared in two documents, each with one of its supertypes.
pub fn partial_index() -> Vec<u8> {
    let part = |path: &str, supertype: &str, kind: u64, extra: Vec<u8>| {
        message(
            2,
            &[
                string(1, path),
                definition(SCIP_PLAYER, packed(1, &[0, 0, 6]), Vec::new()),
                definition(supertype, packed(1, &[5, 0, 6]), Vec::new()),
                information(SCIP_PLAYER, kind, &[implementation(supertype), extra]),
                information(supertype, 7, &[]),
            ],
        )
    };
    [
        part("A.cs", SCIP_ACTOR, 7, string(6, "Player")),
        part("B.cs", SCIP_HEALTH, 0, Vec::new()),
    ]
    .concat()
}

/// A two-document index covering every range encoding.
pub fn scip_index() -> Vec<u8> {
    let player = message(
        2,
        &[
            string(1, "Assets\\Scripts\\Player.cs"),
            definition(
                SCIP_PLAYER,
                packed(1, &[0, 0, 6]),
                packed(7, &[0, 0, 20, 1]),
            ),
            definition(
                SCIP_UPDATE,
                message(8, &[number(1, 2)]),
                message(11, &[number(1, 2), number(3, 6)]),
            ),
            reference(SCIP_JUMP, 4),
            definition(
                SCIP_JUMP,
                [number(1, 8), number(1, 0), number(1, 4)].concat(),
                packed(7, &[8, 0, 12, 1]),
            ),
            reference(SCIP_APPLY, 10),
            reference("local 3", 10),
            reference("scip-dotnet nuget . . UnityEngine/Input#", 4),
            information(SCIP_PLAYER, 7, &[implementation(SCIP_ACTOR)]),
            information(SCIP_JUMP, 26, &[message(7, &[string(5, SCIP_SIGNATURE)])]),
        ],
    );
    let health = message(
        2,
        &[
            string(1, "Assets/Scripts/Health.cs"),
            definition(
                SCIP_HEALTH,
                message(9, &[number(3, 0)]),
                message(11, &[number(3, 8)]),
            ),
            definition(SCIP_APPLY, packed(1, &[2, 0, 4]), packed(7, &[2, 0, 6, 1])),
            definition(SCIP_ACTOR, packed(1, &[10, 0, 4]), Vec::new()),
            definition(SCIP_DAMAGEABLE, packed(1, &[12, 0, 4]), Vec::new()),
            information(SCIP_HEALTH, 7, &[implementation(SCIP_DAMAGEABLE)]),
            information(SCIP_ACTOR, 7, &[]),
            information(SCIP_DAMAGEABLE, 21, &[string(6, "IDamageable")]),
        ],
    );
    [player, health].concat()
}
