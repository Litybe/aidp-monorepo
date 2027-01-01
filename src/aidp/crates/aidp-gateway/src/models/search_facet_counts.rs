use aidp_api_types::{SessionSearchFacet, SessionSearchFacets, SessionSearchRole};
use std::collections::{BTreeMap, HashMap};

/// Hits counted per provider, project and role while a search runs.
#[derive(Default)]
pub(crate) struct SearchFacetCounts {
    providers: BTreeMap<String, u32>,
    projects: BTreeMap<String, (String, u32)>,
    roles: HashMap<SessionSearchRole, u32>,
}

impl SearchFacetCounts {
    /// Counts `count` for the provider, and for the project when both its id and name are known.
    pub(crate) fn add_session(
        &mut self,
        provider: &str,
        (id, name): &(Option<String>, Option<String>),
        count: u32,
    ) {
        *self.providers.entry(provider.to_string()).or_insert(0) += count;
        if let (Some(id), Some(name)) = (id, name) {
            let entry = self
                .projects
                .entry(id.clone())
                .or_insert_with(|| (name.clone(), 0));
            entry.1 += count;
        }
    }

    pub(crate) fn add_role(&mut self, role: SessionSearchRole) {
        *self.roles.entry(role).or_insert(0) += 1;
    }

    /// The facets of the response: every role is listed, even without a hit.
    pub(crate) fn into_facets(self) -> SessionSearchFacets {
        SessionSearchFacets {
            providers: self
                .providers
                .into_iter()
                .map(|(key, count)| SessionSearchFacet {
                    label: key.clone(),
                    key,
                    count,
                })
                .collect(),
            projects: self
                .projects
                .into_iter()
                .map(|(key, (label, count))| SessionSearchFacet { key, label, count })
                .collect(),
            roles: [
                SessionSearchRole::User,
                SessionSearchRole::Assistant,
                SessionSearchRole::Tool,
            ]
            .into_iter()
            .map(|r| SessionSearchFacet {
                key: role_key(r).to_string(),
                label: role_label(r).to_string(),
                count: *self.roles.get(&r).unwrap_or(&0),
            })
            .collect(),
        }
    }
}

fn role_key(role: SessionSearchRole) -> &'static str {
    match role {
        SessionSearchRole::User => "user",
        SessionSearchRole::Assistant => "assistant",
        SessionSearchRole::Tool => "tool",
    }
}

fn role_label(role: SessionSearchRole) -> &'static str {
    match role {
        SessionSearchRole::User => "Messages utilisateur",
        SessionSearchRole::Assistant => "Réponses agent",
        SessionSearchRole::Tool => "Sorties d'outils",
    }
}
