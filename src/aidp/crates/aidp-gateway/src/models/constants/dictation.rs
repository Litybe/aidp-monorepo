//! Cloud dictation: files under `~/.aidp`, Gemini endpoint and recognition hints.

pub const DICTATION_SEGMENT: &str = "dictation";
pub const SESSION_SEGMENT: &str = "session";
/// Holds the Gemini API key alone; the daemon never logs nor returns it.
pub const KEY_FILE: &str = "gemini-key.txt";
/// The user's own terms, one per line.
pub const VOCABULARY_FILE: &str = "dictation-vocabulary.txt";
pub const TOKEN_URL: &str = "https://generativelanguage.googleapis.com/v1beta/auth_tokens";
pub const HEADER_API_KEY: &str = "x-goog-api-key";
/// Most terms Gemini accepts in one session.
pub const MAX_TERMS: usize = 1000;
pub const NOT_CONFIGURED: &str = "no Gemini key in ~/.aidp/gemini-key.txt";
pub const INVALID_ANSWER: &str = "Gemini answered without a token";
pub const UNREACHABLE: &str = "Gemini is unreachable";

/// Terms of the user's work a general recognizer gets wrong.
pub const DEFAULT_TERMS: &[&str] = &[
    "AIDP",
    "AIDP Desk",
    "AIDP Studio",
    "PixelHood",
    "Hermes",
    "Claude Code",
    "Anthropic",
    "OpenAI",
    "Gemini",
    "Antigravity",
    "daemon",
    "worktree",
    "gateway",
    "pipeline",
    "workflow",
    "prompt",
    "token",
    "commit",
    "merge",
    "rebase",
    "push",
    "pull request",
    "PR",
    "issue",
    "GitHub",
    "CI",
    "build",
    "release",
    "refactoring",
    "review",
    "backend",
    "frontend",
    "API",
    "JSON",
    "YAML",
    "SQLite",
    "Rust",
    "cargo",
    "clippy",
    "nextest",
    "TypeScript",
    "React",
    "Vite",
    "Tauri",
    "Kotlin",
    "APK",
    "WebView",
    "MCP",
    "RAG",
    "Obsidian",
    "Vault",
    "Unity",
    "C#",
    "MonoBehaviour",
    "ScriptableObject",
    "prefab",
    "shader",
    "HLSL",
    "sprite",
    "tileset",
    "tilemap",
    "LDtk",
    "Aseprite",
    "PixelLab",
    "pixel art",
    "metroidvania",
    "gameplay",
];
