//! The niches as a tree: who is above, below or folded away, where cards go, and the totals.
use crate::db::MarketNode;
use crate::evaluate::{FRAMEWORKS, StepResult};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::sync::LazyLock;

pub const LEVELS: [&str; 5] = ["root", "core-market", "submarket", "niche", "sub-niche"];

pub fn child_level(parent: &str) -> &'static str {
    let at = LEVELS.iter().position(|l| *l == parent).unwrap_or(0);
    LEVELS[(at + 1).min(LEVELS.len() - 1)]
}

pub fn level_name(level: &str) -> &str {
    match level {
        "root" => "Root",
        "core-market" => "Core market",
        "submarket" => "Submarket",
        "niche" => "Niche",
        "sub-niche" => "Sub-niche",
        other => other,
    }
}

/// Children in the order they were added.
pub fn children(nodes: &[MarketNode]) -> HashMap<&str, Vec<&MarketNode>> {
    let mut map: HashMap<&str, Vec<&MarketNode>> = HashMap::new();
    for node in nodes {
        if let Some(parent) = &node.parent_id {
            map.entry(parent).or_default().push(node);
        }
    }
    map
}

/// Niches with no parent, or whose parent is gone.
pub fn roots(nodes: &[MarketNode]) -> Vec<&MarketNode> {
    let ids: HashSet<&str> = nodes.iter().map(|n| n.id.as_str()).collect();
    nodes.iter().filter(|n| n.parent_id.as_ref().is_none_or(|p| !ids.contains(p.as_str()))).collect()
}

/// Everything under a niche, not including the niche itself.
pub fn below(nodes: &[MarketNode], id: &str) -> HashSet<String> {
    let children = children(nodes);
    let mut found = HashSet::new();
    let mut queue = vec![id];
    while let Some(next) = queue.pop() {
        for child in children.get(next).into_iter().flatten() {
            if child.id != id && found.insert(child.id.clone()) {
                queue.push(&child.id);
            }
        }
    }
    found
}

/// From the top of the tree down to and including the niche.
pub fn path_to<'a>(nodes: &'a [MarketNode], id: &str) -> Vec<&'a MarketNode> {
    let mut path: Vec<&MarketNode> = vec![];
    let mut next = nodes.iter().find(|n| n.id == id);
    while let Some(node) = next.filter(|n| !path.iter().any(|p| p.id == n.id)) {
        path.push(node);
        next = node.parent_id.as_ref().and_then(|p| nodes.iter().find(|n| n.id == *p));
    }
    path.reverse();
    path
}

/// The names above a niche, as "Health / Fitness".
pub fn path_text(nodes: &[MarketNode], id: &str) -> String {
    let path = path_to(nodes, id);
    let above = path.iter().take(path.len().saturating_sub(1));
    above.map(|n| n.label.as_str()).collect::<Vec<_>>().join(" / ")
}

/// For every niche inside a folded branch, the folded niche that stands for it.
pub fn folded_into(nodes: &[MarketNode]) -> HashMap<String, String> {
    let children = children(nodes);
    let mut folded = HashMap::new();
    let mut seen = HashSet::new();
    let mut queue: Vec<(&MarketNode, Option<&str>)> = roots(nodes).into_iter().map(|n| (n, None)).collect();
    while let Some((node, into)) = queue.pop() {
        if !seen.insert(node.id.as_str()) {
            continue;
        }
        if let Some(into) = into {
            folded.insert(node.id.clone(), into.to_string());
        }
        let next = into.or(node.collapsed.then_some(node.id.as_str()));
        queue.extend(children.get(node.id.as_str()).into_iter().flatten().map(|c| (*c, next)));
    }
    folded
}

/// A free spot in the column to the right of a parent.
pub fn spot_under(nodes: &[MarketNode], parent: &MarketNode) -> (f64, f64) {
    let children = nodes.iter().filter(|n| n.parent_id.as_ref() == Some(&parent.id));
    let (x, mut y) = children
        .map(|c| (c.x, c.y + 160.0))
        .reduce(|a, b| (a.0.max(b.0), a.1.max(b.1)))
        .unwrap_or((parent.x + 340.0, parent.y));
    // A card is 240 wide and at most about 160 high.
    while let Some(n) = nodes.iter().find(|n| (n.x - x).abs() < 250.0 && (n.y - y).abs() < 155.0) {
        y = n.y + 160.0;
    }
    (x, y)
}

/// Top left corners for a tidy tree from left to right. Every parent is centred next to its children.
/// Folded branches take no room and keep their place next to the niche they are folded into.
pub fn layout(nodes: &[MarketNode], height: impl Fn(&MarketNode) -> f64) -> Vec<(String, f64, f64)> {
    const COLUMN: f64 = 340.0;
    const GAP: f64 = 24.0;
    type Children<'a> = HashMap<&'a str, Vec<&'a MarketNode>>;

    /// Places a branch below `top` and returns where it ends.
    fn place<'a>(
        node: &'a MarketNode,
        depth: usize,
        top: f64,
        children: &Children<'a>,
        height: &dyn Fn(&MarketNode) -> f64,
        out: &mut HashMap<&'a str, (f64, f64)>,
    ) -> f64 {
        let own = height(node);
        out.insert(&node.id, (depth as f64 * COLUMN, top));
        let under = if node.collapsed { None } else { children.get(node.id.as_str()) };
        let under: Vec<_> = under.into_iter().flatten().filter(|c| !out.contains_key(c.id.as_str())).collect();
        let (Some(first), Some(last)) = (under.first(), under.last()) else {
            return top + own + GAP;
        };
        // A parent that is taller than its children pushes them down to its middle.
        let total: f64 = under.iter().map(|c| height(c) + GAP).sum::<f64>() - GAP;
        let mut end = top + ((own - total) / 2.0).max(0.0);
        for child in &under {
            end = place(child, depth + 1, end, children, height, out);
        }
        let middle = |n: &MarketNode, out: &HashMap<&str, (f64, f64)>| out[n.id.as_str()].1 + height(n) / 2.0;
        let y = (middle(first, out) + middle(last, out)) / 2.0 - own / 2.0;
        out.insert(&node.id, (depth as f64 * COLUMN, y.max(top)));
        end.max(y.max(top) + own + GAP)
    }

    let children = children(nodes);
    let mut out = HashMap::new();
    let mut top = 0.0;
    for root in roots(nodes) {
        top = place(root, 0, top, &children, &height, &mut out);
    }
    let folded = folded_into(nodes);
    let by_id: HashMap<&str, &MarketNode> = nodes.iter().map(|n| (n.id.as_str(), n)).collect();
    nodes
        .iter()
        .filter_map(|n| match folded.get(&n.id) {
            Some(into) => {
                let (x, y) = out.get(into.as_str())?;
                let from = by_id.get(into.as_str())?;
                Some((n.id.clone(), n.x + x - from.x, n.y + y - from.y))
            }
            None => out.get(n.id.as_str()).map(|(x, y)| (n.id.clone(), *x, *y)),
        })
        .collect()
}

/// Accepted earlier steps that changed after this one was last saved.
pub fn changed_since(steps: &[StepResult], step: i64) -> Vec<i64> {
    let Some(own) = steps.iter().find(|s| s.step == step && s.accepted) else {
        return vec![];
    };
    let later = |s: &&StepResult| s.step < step && s.accepted && s.updated_at > own.updated_at;
    steps.iter().filter(later).map(|s| s.step).collect()
}

/// Frameworks that count towards the fit score. The 24 Steps join once they are all accepted.
pub static SCORED_COUNT: LazyLock<usize> = LazyLock::new(|| FRAMEWORKS.iter().filter(|f| f.weight > 0.0).count() + 1);

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Band {
    TooEarly,
    Strong,
    Moderate,
    Weak,
    Poor,
}

impl Band {
    /// With fewer than five frameworks a score says too little to call it strong or weak.
    pub fn of(score: f64, basis: i64) -> Self {
        match score {
            _ if basis < 5 => Self::TooEarly,
            s if s >= 80.0 => Self::Strong,
            s if s >= 60.0 => Self::Moderate,
            s if s >= 40.0 => Self::Weak,
            _ => Self::Poor,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            Self::TooEarly => "Too early to tell",
            Self::Strong => "Strong fit",
            Self::Moderate => "Moderate fit",
            Self::Weak => "Weak fit",
            Self::Poor => "Poor fit",
        }
    }
}

#[derive(Default, Debug)]
pub struct Stats {
    pub depth: usize,
    pub levels: BTreeMap<String, usize>,
    pub status: BTreeMap<String, usize>,
    pub competition: BTreeMap<String, usize>,
    pub tags: BTreeSet<String>,
    pub pains: usize,
    pub audiences: usize,
    pub scored: usize,
    pub average: f64,
    /// Share of the niches that is fully researched, 0-1.
    pub coverage: f64,
}

pub fn stats(nodes: &[MarketNode]) -> Stats {
    let mut s = Stats::default();
    let mut total = 0.0;
    for n in nodes {
        *s.levels.entry(n.level.clone()).or_default() += 1;
        *s.status.entry(n.research_status.clone()).or_default() += 1;
        *s.competition.entry(n.competition.clone().unwrap_or("unknown".into())).or_default() += 1;
        s.tags.extend(n.tags.iter().cloned());
        s.pains += n.pain_points.len();
        s.audiences += n.audiences.len();
        s.depth = s.depth.max(path_to(nodes, &n.id).len());
        if let Some(score) = n.validation_score {
            total += score;
            s.scored += 1;
        }
    }
    s.average = total / s.scored.max(1) as f64;
    s.coverage = s.status.get("complete").copied().unwrap_or(0) as f64 / nodes.len().max(1) as f64;
    s
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn node(id: &str, parent: Option<&str>) -> MarketNode {
        MarketNode {
            id: id.into(),
            label: id.into(),
            level: "niche".into(),
            parent_id: parent.map(Into::into),
            research_status: "not-started".into(),
            ..Default::default()
        }
    }

    /// top → a (→ a1, a2), b. "lost" points at a parent that is gone.
    fn sample() -> Vec<MarketNode> {
        let of = [("top", None), ("a", Some("top")), ("b", Some("top")), ("a1", Some("a")), ("a2", Some("a"))];
        let mut nodes: Vec<_> = of.iter().map(|(id, parent)| node(id, *parent)).collect();
        nodes.push(node("lost", Some("gone")));
        nodes
    }

    #[test]
    fn the_tree_can_be_walked() {
        let mut nodes = sample();
        assert_eq!(below(&nodes, "top").len(), 4);
        assert_eq!(path_text(&nodes, "a1"), "top / a");
        assert_eq!(roots(&nodes).iter().map(|n| n.id.as_str()).collect::<Vec<_>>(), ["top", "lost"]);
        nodes[1].collapsed = true;
        let folded = folded_into(&nodes);
        assert_eq!((folded.len(), folded["a1"].as_str()), (2, "a"));
        assert_eq!((child_level("root"), child_level("sub-niche")), ("core-market", "sub-niche"));
        // A loop in damaged data must not hang anything.
        nodes[0].parent_id = Some("a1".into());
        assert_eq!(below(&nodes, "top").len(), 4);
        assert_eq!(path_to(&nodes, "a1").len(), 3);
        assert_eq!(layout(&nodes, |_| 80.0).len(), 1);
    }

    #[test]
    fn cards_never_overlap() {
        let mut nodes = sample();
        let height = |n: &MarketNode| if n.id == "a" { 400.0 } else { 80.0 };
        for folded in [false, true] {
            nodes[1].collapsed = folded;
            let placed = layout(&nodes, height);
            assert_eq!(placed.len(), nodes.len());
            let hidden = folded_into(&nodes);
            let shown: Vec<_> = placed.iter().filter(|p| !hidden.contains_key(&p.0)).collect();
            for (i, a) in shown.iter().enumerate() {
                for b in &shown[i + 1..] {
                    let tall = |id: &str| height(nodes.iter().find(|n| n.id == id).unwrap());
                    let apart = a.2 + tall(&a.0) <= b.2 || b.2 + tall(&b.0) <= a.2;
                    assert!(a.1 != b.1 || apart, "{a:?} {b:?}");
                }
            }
        }
        // A folded branch moves along with the niche it is folded into.
        let at =
            |placed: &[(String, f64, f64)], id: &str| placed.iter().find(|p| p.0 == id).map(|p| (p.1, p.2)).unwrap();
        let placed = layout(&nodes, height);
        assert_eq!(at(&placed, "a1"), at(&placed, "a"));
    }

    #[test]
    fn a_changed_step_flags_the_accepted_ones_after_it() {
        let step = |step, accepted, updated_at| StepResult { step, accepted, updated_at, ..Default::default() };
        let steps = [step(1, true, 50), step(2, true, 20), step(3, false, 90), step(4, true, 30)];
        assert_eq!(changed_since(&steps, 2), [1]);
        assert_eq!(changed_since(&steps, 4), [1]);
        assert!(changed_since(&steps, 3).is_empty());
    }

    #[test]
    fn totals_and_bands() {
        let mut nodes = sample();
        nodes[1].validation_score = Some(80.0);
        nodes[2].validation_score = Some(40.0);
        nodes[2].research_status = "complete".into();
        let s = stats(&nodes);
        assert_eq!((s.depth, s.scored, s.average), (3, 2, 60.0));
        assert_eq!((s.coverage * 6.0).round(), 1.0);
        assert_eq!(Band::of(90.0, 4), Band::TooEarly);
        assert_eq!(Band::of(60.0, 5), Band::Moderate);
        assert_eq!(*SCORED_COUNT, 9);
    }
}
