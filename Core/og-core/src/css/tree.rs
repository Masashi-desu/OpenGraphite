//! CSS matches the browser's tree. Only authored elements have editable
//! byte ranges. Append virtual containers outside the authored index space
//! and visit parents first, preserving source indices for scopes and edits.
use super::{Document, Element};
use std::collections::HashMap;

fn implicit_group(tag: &str) -> Option<&'static str> {
    match tag {
        "tr" => Some("tbody"),
        "col" => Some("colgroup"),
        _ => None,
    }
}
fn virtual_parent(nodes: &mut Vec<Element>, tag: &str) -> usize {
    let index = nodes.len();
    nodes.push(Element {
        tag: tag.into(),
        attrs: Vec::new(),
        open: 0..0,
        close: 0..0,
        parent: None,
        children: Vec::new(),
        depth: 0,
        ordinal: 1,
        type_index: 1,
        subtree_end: index + 1,
        void: false,
        foreign: false,
        direct: false,
        content: String::new(),
        path: String::new(),
        selector: None,
    });
    index
}
fn group_table_children(nodes: &mut Vec<Element>, table: usize) {
    let mut last = None;
    for child in std::mem::take(&mut nodes[table].children) {
        if let Some(tag) = implicit_group(&nodes[child].tag) {
            let index = match last {
                Some((prev, i)) if prev == tag => i,
                _ => {
                    let group = virtual_parent(nodes, tag);
                    last = Some((tag, group));
                    nodes[table].children.push(group);
                    group
                }
            };
            nodes[index].children.push(child);
        } else {
            last = None;
            nodes[table].children.push(child);
        }
    }
}

pub(super) fn projected<'a>(doc: &Document<'a>) -> Option<(Document<'a>, Vec<usize>)> {
    let elements = &doc.elements;
    let html = doc
        .roots
        .iter()
        .copied()
        .find(|&i| elements[i].tag == "html");
    let sections = html.map_or(&doc.roots, |h| &elements[h].children);
    let section = |tag: &str| sections.iter().copied().find(|&i| elements[i].tag == tag);
    let (head, body) = (section("head"), section("body"));
    let table_needs_group = |n: &Element| {
        n.tag == "table"
            && n.children
                .iter()
                .any(|&i| implicit_group(&elements[i].tag).is_some())
    };
    if html.is_some() && head.is_some() && body.is_some() && !elements.iter().any(table_needs_group)
    {
        return None;
    }

    let mut nodes = elements.clone();
    let root = html.unwrap_or_else(|| virtual_parent(&mut nodes, "html"));
    let header = head.unwrap_or_else(|| virtual_parent(&mut nodes, "head"));
    let main = body.unwrap_or_else(|| virtual_parent(&mut nodes, "body"));
    let mut in_head = true;
    for &i in sections {
        if i == header {
            in_head = false;
            continue;
        }
        if i == main {
            in_head = false;
            continue;
        }
        if in_head && head.is_none() && crate::html::head_content(&elements[i].tag) {
            nodes[header].children.push(i);
        } else {
            in_head = false;
            nodes[main].children.push(i);
        }
    }
    // In a malformed mixed fragment keep standalone siblings in the
    // document instead of silently losing their selectors.
    if html.is_some() {
        nodes[main]
            .children
            .extend(doc.roots.iter().copied().filter(|&i| i != root));
    }
    nodes[root].children = vec![header, main];
    for (i, e) in elements.iter().enumerate() {
        if table_needs_group(e) {
            group_table_children(&mut nodes, i)
        }
    }

    let mut order = Vec::with_capacity(nodes.len());
    let mut stack = vec![root];
    let mut types = HashMap::new();
    while let Some(i) = stack.pop() {
        order.push(i);
        let depth = nodes[i].depth;
        for pos in 0..nodes[i].children.len() {
            let index = nodes[i].children[pos];
            let child = &mut nodes[index];
            child.parent = Some(i);
            child.ordinal = pos + 1;
            child.depth = depth + 1;
            let count = types.entry((i, child.tag.clone())).or_insert(0usize);
            *count += 1;
            child.type_index = *count;
        }
        stack.extend(nodes[i].children.iter().rev().copied());
    }
    Some((
        Document {
            raw: doc.raw,
            url: doc.url.clone(),
            roots: vec![root],
            elements: nodes,
            diagnostics: Vec::new(),
            bounds: Vec::new(),
            counts: HashMap::new(),
            media: Vec::new(),
        },
        order,
    ))
}
