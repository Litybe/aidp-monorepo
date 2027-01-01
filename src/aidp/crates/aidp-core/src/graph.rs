//! Layering of a dependency graph given as indices.

/// The nodes no layer can hold: a cycle, a dependency outside the graph, or anything waiting on one.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct CycleError {
    pub(crate) stuck: Vec<usize>,
}

/// Layers of the nodes `0..deps.len()`, each holding, in index order, the nodes whose dependencies
/// sit in earlier layers. A dependency `>= deps.len()` never resolves.
pub(crate) fn layers(deps: &[Vec<usize>]) -> Result<Vec<Vec<usize>>, CycleError> {
    let mut placed = vec![false; deps.len()];
    let mut layers = Vec::new();
    loop {
        let layer: Vec<usize> = (0..deps.len())
            .filter(|&node| {
                !placed[node] && deps[node].iter().all(|&dep| placed.get(dep) == Some(&true))
            })
            .collect();
        if layer.is_empty() {
            break;
        }
        for &node in &layer {
            placed[node] = true;
        }
        layers.push(layer);
    }
    let stuck: Vec<usize> = (0..deps.len()).filter(|&node| !placed[node]).collect();
    if stuck.is_empty() {
        Ok(layers)
    } else {
        Err(CycleError { stuck })
    }
}

#[cfg(test)]
#[path = "../tests/unit/graph_tests.rs"]
mod tests;
