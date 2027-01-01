use crate::args::skills::SkillsOp;
use crate::models::command_output::CommandOutput;

pub fn run(op: SkillsOp) -> anyhow::Result<CommandOutput> {
    match op {
        SkillsOp::Resolve { name } => resolve_skill(&name),
        SkillsOp::List => list_skills(),
    }
}

fn resolve_skill(name: &str) -> anyhow::Result<CommandOutput> {
    let search = aidp_core::skills::default_search_paths();
    let refs: Vec<&std::path::Path> = search.iter().map(|p| p.as_path()).collect();
    match aidp_core::skills::resolve(name, &refs) {
        Some(path) => Ok(CommandOutput::text(path.display().to_string())),
        None => anyhow::bail!("skill not found: {name}"),
    }
}

fn list_skills() -> anyhow::Result<CommandOutput> {
    let search = aidp_core::skills::default_search_paths();
    let refs: Vec<&std::path::Path> = search.iter().map(|p| p.as_path()).collect();
    Ok(CommandOutput::text(serde_json::to_string(
        &aidp_core::skills::list(&refs),
    )?))
}
