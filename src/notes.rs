//! The markdown in a niche's note, which may come from an Obsidian vault.
use crate::db::MarketNode;
use crate::tree::{LEVELS, children, roots};

/// Properties at the top of an Obsidian note, and the text after them.
pub fn split_properties(markdown: &str) -> (&str, &str) {
    let end = || {
        let rest = markdown.strip_prefix("---\n")?;
        let close = if rest.starts_with("---\n") || rest == "---" {
            0
        } else {
            rest.find("\n---\n").map(|i| i + 1).or(rest.strip_suffix("\n---").map(|r| r.len() + 1))?
        };
        let after = &rest[close + 3..];
        Some(markdown.len() - after.trim_start_matches('\n').len())
    };
    markdown.split_at(end().unwrap_or(0))
}

/// The other way round. Text always starts on a line of its own, or it would break the properties.
pub fn join_properties(properties: &str, text: &str) -> String {
    let gap = if properties.is_empty() || properties.ends_with('\n') || text.is_empty() { "" } else { "\n\n" };
    format!("{properties}{gap}{text}")
}

/// Every [[link]] as (whole link, name, shown text). [[folder/Name#heading|text]] gives "Name" and "text".
fn links(markdown: &str) -> Vec<(&str, &str, &str)> {
    let mut found = vec![];
    let mut rest = markdown;
    while let Some(start) = rest.find("[[") {
        let from = &rest[start..];
        let Some(end) = from.find("]]") else { break };
        let inner = &from[2..end];
        if inner.contains(['[', ']', '\n']) {
            rest = &from[2..];
            continue;
        }
        let target = inner.split(['|', '#']).next().unwrap_or_default();
        let name = target.rsplit('/').next().unwrap_or_default();
        let name = name.strip_suffix(".md").unwrap_or(name).trim();
        if !name.is_empty() {
            let shown = inner.split_once('|').map_or(name, |(_, text)| text.trim());
            found.push((&from[..end + 2], name, shown));
        }
        rest = &from[end + 2..];
    }
    found
}

/// Names a note links to, each once.
pub fn wiki_links(markdown: &str) -> Vec<String> {
    let mut names: Vec<String> = vec![];
    for (_, name, _) in links(markdown) {
        if !names.iter().any(|n| n.to_lowercase() == name.to_lowercase()) {
            names.push(name.into());
        }
    }
    names
}

/// The preview knows ordinary markdown only, so [[links]] become links to `niche:Name`.
pub fn for_preview(markdown: &str) -> String {
    let mut text = markdown.to_string();
    for (whole, name, shown) in links(markdown) {
        text = text.replace(whole, &format!("[{shown}](<niche:{name}>)"));
    }
    text
}

/// First line of real text.
pub fn preview(markdown: &str) -> String {
    let clean =
        |l: &str| l.trim_start_matches(['>', '-', '*', ' ', '\t']).replace(['*', '_', '`'], "").trim().to_string();
    let mut lines = split_properties(markdown).1.lines().map(clean);
    lines.find(|l| !l.is_empty() && !l.starts_with('#')).unwrap_or_default().chars().take(160).collect()
}

pub fn count_words(markdown: &str) -> usize {
    split_properties(markdown).1.split_whitespace().count()
}

/// The whole map as one readable file.
pub fn tree_as_markdown(nodes: &[MarketNode], date: &str) -> String {
    let children = children(nodes);
    let mut out = format!("# Market Research Tree\n\n*Exported on {date}*\n\n");
    let mut queue: Vec<&MarketNode> = roots(nodes).into_iter().rev().collect();
    while let Some(node) = queue.pop() {
        let depth = LEVELS.iter().position(|l| *l == node.level).unwrap_or(4);
        out += &format!("{} {}\n\n", "#".repeat(depth + 1), node.label);
        if !node.tags.is_empty() {
            out += &format!("**Tags:** {}\n", node.tags.join(", "));
        }
        for (name, items) in [("Pain Points", &node.pain_points), ("Audiences", &node.audiences)] {
            if !items.is_empty() {
                out += &format!("**{name}:**\n{}", items.iter().map(|i| format!("- {i}\n")).collect::<String>());
            }
        }
        if let Some(competition) = &node.competition {
            out += &format!("**Competition:** {competition}\n");
        }
        if let Some(score) = node.validation_score {
            out += &format!("**Validation Score:** {score}/100\n");
        }
        out += &format!("**Research Status:** {}\n\n", node.research_status);
        if !node.markdown.trim().is_empty() {
            out += &format!("{}\n\n", node.markdown.trim());
        }
        out += "---\n\n";
        queue.extend(children.get(node.id.as_str()).into_iter().flatten().rev());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tree::tests::node;

    #[test]
    fn properties_are_kept_apart() {
        let note = "---\ntags: [a]\n---\n\n# Title\n\n- **First** line";
        assert_eq!(split_properties(note), ("---\ntags: [a]\n---\n\n", "# Title\n\n- **First** line"));
        assert_eq!(split_properties("---\na: b\n---"), ("---\na: b\n---", ""));
        assert_eq!(split_properties("text\n---\nmore"), ("", "text\n---\nmore"));
        assert_eq!(join_properties("---\na: b\n---", "Text"), "---\na: b\n---\n\nText");
        assert_eq!(join_properties("---\na: b\n---\n\n", "Text"), "---\na: b\n---\n\nText");
        assert_eq!((join_properties("", "Text"), join_properties("---\n---", "")), ("Text".into(), "---\n---".into()));
        assert_eq!(split_properties("---\nnot closed"), ("", "---\nnot closed"));
        assert_eq!(preview(note), "First line");
        assert_eq!(count_words(note), 5);
    }

    #[test]
    fn links_are_found() {
        let note = "[[Yoga]], [[Markets/Sleep Aids.md#Why|sleep]] and [[yoga]]. Not [[this\none]] or [x](y).";
        assert_eq!(wiki_links(note), ["Yoga", "Sleep Aids"]);
        assert!(for_preview(note).starts_with("[Yoga](<niche:Yoga>), [sleep](<niche:Sleep Aids>) and"));
    }

    #[test]
    fn the_tree_becomes_one_file() {
        let mut nodes = vec![node("Top", None), node("Second", None), node("Under", Some("Top"))];
        nodes[0].level = "root".into();
        nodes[2].pain_points = vec!["Too dear".into()];
        nodes[2].markdown = "Note text".into();
        let text = tree_as_markdown(&nodes, "today");
        let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} missing in {text}"));
        assert!(at("# Top") < at("#### Under") && at("#### Under") < at("#### Second"));
        assert!(text.contains("**Pain Points:**\n- Too dear\n**Research") && text.contains("Note text"));
    }
}
