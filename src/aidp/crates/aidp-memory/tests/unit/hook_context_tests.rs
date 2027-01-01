use super::*;
use crate::models::enums::source::Source;
use crate::models::new_memory::NewMemory;
use crate::store::MemoryStore;
use crate::test_support::HashEmbedder;

const PROJECT: &str = "pixelhood";

fn active(manager: &MemoryManager<'_>, project: &str, kind: MemoryKind, title: &str, text: &str) {
    let mut new = NewMemory::proposal(project, kind, title, text);
    new.status = MemoryStatus::Active;
    manager.add(new).unwrap();
}

#[test]
fn the_digest_starts_with_preferences_and_includes_global() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Fact,
        "Un fait",
        "Texte long du fait.",
    );
    active(
        &manager,
        GLOBAL_PROJECT,
        MemoryKind::Preference,
        "Francais",
        "Repondre en francais.",
    );
    let digest = manager.session_digest(PROJECT).unwrap();
    let preference = digest.find("Francais").unwrap();
    let fact = digest.find("Un fait").unwrap();
    assert!(preference < fact);
    assert!(!digest.contains("Texte long"));
}

#[test]
fn an_empty_project_has_no_digest() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    assert_eq!(manager.session_digest(PROJECT).unwrap(), "");
}

#[test]
fn a_prompt_about_a_memory_recalls_it_and_marks_it_used() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Meta des sprites",
        "Le filterMode doit rester Point a chaque import.",
    );
    let block = manager
        .prompt_recall(
            PROJECT,
            "pourquoi le filterMode change sur ce sprite ?",
            None,
        )
        .unwrap();
    assert!(block.contains("M-1 (gotcha) Meta des sprites: Le filterMode"));
    assert_eq!(manager.get(PROJECT, "M-1").unwrap().uses, 1);
}

#[test]
fn a_prompt_sharing_one_word_recalls_nothing() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Meta des sprites",
        "Filtre Point.",
    );
    for prompt in ["sprite", "dessine un sprite de chat", "oui"] {
        assert_eq!(
            manager.prompt_recall(PROJECT, prompt, None).unwrap(),
            "",
            "{prompt}"
        );
    }
    assert_eq!(manager.get(PROJECT, "M-1").unwrap().uses, 0);
}

#[test]
fn a_recall_keeps_the_closest_memories() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    for (title, text) in [
        (
            "Dash vitesse joueur",
            "Le dash conserve la vitesse du joueur.",
        ),
        (
            "Dash camera joueur",
            "Le dash secoue la camera autour du joueur.",
        ),
        ("Dash audio joueur", "Le dash joue un son pour le joueur."),
        (
            "Dash particules joueur",
            "Le dash emet des particules pres du joueur.",
        ),
    ] {
        active(&manager, PROJECT, MemoryKind::Fact, title, text);
    }
    let block = manager
        .prompt_recall(PROJECT, "dash joueur vitesse", None)
        .unwrap();
    assert_eq!(block.lines().count(), 1 + PROMPT_RECALL_MAX);
    assert!(block
        .lines()
        .nth(1)
        .unwrap()
        .contains("Dash vitesse joueur"));
}

fn clocked(store: &MemoryStore, days_ago: i64) -> MemoryManager<'_> {
    MemoryManager::with_clock(
        store,
        Box::new(move || chrono::Utc::now() - chrono::Duration::days(days_ago)),
    )
}

#[test]
fn a_fresh_unused_memory_beats_an_old_heavily_used_one() {
    let store = MemoryStore::open_in_memory().unwrap();
    let old = clocked(&store, 400);
    active(&old, PROJECT, MemoryKind::Fact, "Vieux fait", "Ancien.");
    let listed = old.list(PROJECT, &Default::default()).unwrap();
    for _ in 0..50 {
        old.mark_used(&listed).unwrap();
    }
    let now = MemoryManager::new(&store);
    active(&now, PROJECT, MemoryKind::Fact, "Fait recent", "Neuf.");
    let digest = now.session_digest(PROJECT).unwrap();
    assert!(digest.find("Fait recent").unwrap() < digest.find("Vieux fait").unwrap());
}

#[test]
fn a_preference_stays_ahead_of_a_fact_with_a_close_score() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(&manager, PROJECT, MemoryKind::Fact, "Un fait", "Texte.");
    active(
        &manager,
        PROJECT,
        MemoryKind::Preference,
        "Une pref",
        "Texte.",
    );
    let digest = manager.session_digest(PROJECT).unwrap();
    assert!(digest.find("Une pref").unwrap() < digest.find("Un fait").unwrap());
}

#[test]
fn equal_scores_keep_the_insertion_order() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    for title in ["Alpha", "Bravo", "Charlie"] {
        active(&manager, PROJECT, MemoryKind::Fact, title, "Texte.");
    }
    let digest = manager.session_digest(PROJECT).unwrap();
    let positions: Vec<usize> = ["Alpha", "Bravo", "Charlie"]
        .iter()
        .map(|title| digest.find(title).unwrap())
        .collect();
    assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
}

fn embed_memories(store: &MemoryStore, embedder: &HashEmbedder) {
    crate::embedding_index::embed_pending(store, embedder, PROJECT, Some(Source::Memory)).unwrap();
}

#[test]
fn a_vector_recalls_a_memory_that_shares_no_word_with_the_prompt() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Saut du joueur",
        "Limiter le saut.",
    );
    active(
        &manager,
        PROJECT,
        MemoryKind::Fact,
        "Audio",
        "Mixer musique.",
    );
    let embedder = HashEmbedder::new("hash");
    embed_memories(&store, &embedder);
    let block = manager
        .prompt_recall(PROJECT, "bondir haut", Some(&embedder))
        .unwrap();
    assert!(block.contains("Saut du joueur"), "{block}");
    assert!(!block.contains("Audio"));
}

#[test]
fn without_an_embedder_the_recall_is_lexical() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Saut du joueur",
        "Limiter le saut.",
    );
    assert_eq!(
        manager.prompt_recall(PROJECT, "bondir haut", None).unwrap(),
        ""
    );
    let block = manager
        .prompt_recall(PROJECT, "limiter le saut du joueur", None)
        .unwrap();
    assert!(block.contains("Saut du joueur"));
}

#[test]
fn an_unrelated_prompt_recalls_nothing_even_with_an_embedder() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Saut du joueur",
        "Limiter le saut.",
    );
    let embedder = HashEmbedder::new("hash");
    embed_memories(&store, &embedder);
    let block = manager
        .prompt_recall(PROJECT, "quelle meteo demain matin", Some(&embedder))
        .unwrap();
    assert_eq!(block, "");
    assert_eq!(manager.get(PROJECT, "M-1").unwrap().uses, 0);
}

#[test]
fn a_short_prompt_still_recalls_by_vector() {
    let store = MemoryStore::open_in_memory().unwrap();
    let manager = MemoryManager::new(&store);
    active(
        &manager,
        PROJECT,
        MemoryKind::Gotcha,
        "Saut du joueur",
        "Limiter le saut.",
    );
    let embedder = HashEmbedder::new("hash");
    embed_memories(&store, &embedder);
    let block = manager
        .prompt_recall(PROJECT, "saut", Some(&embedder))
        .unwrap();
    assert!(block.contains("Saut du joueur"));
    assert_eq!(manager.prompt_recall(PROJECT, "saut", None).unwrap(), "");
}
