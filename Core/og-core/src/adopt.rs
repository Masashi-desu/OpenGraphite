//! Adoption is explicit and revision-bound. A selector is accepted only when it
//! is the unique selector already offered by the graph.
use super::*;
use crate::{
    graph::Graph,
    html::{Document, patched},
    project::Card,
};

pub(crate) fn diff(path: &Path, old: &str, new: &str) -> Value {
    let (a, b) = (
        old.split('\n').collect::<Vec<_>>(),
        new.split('\n').collect::<Vec<_>>(),
    );
    let prefix = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let suffix = a[prefix..]
        .iter()
        .rev()
        .zip(b[prefix..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let start = prefix.saturating_sub(3);
    let (n, m) = (a.len() - suffix, b.len() - suffix);
    let (end_a, end_b) = ((n + 3).min(a.len()), (m + 3).min(b.len()));
    let path = display(path);
    let mut out = format!(
        "--- {path}\n+++ {path}\n@@ -{},{} +{},{} @@\n",
        start + 1,
        end_a - start,
        start + 1,
        end_b - start
    );
    for (mark, lines) in [
        (' ', &a[start..prefix]),
        ('-', &a[prefix..n]),
        ('+', &b[prefix..m]),
        (' ', &a[n..end_a]),
    ] {
        for line in lines {
            out.push(mark);
            out.push_str(line);
            out.push('\n')
        }
    }
    json!({"path":path,"beforeHash":stable(old),"afterHash":stable(new),"unifiedDiff":out})
}

pub(crate) fn unused(used: &mut HashSet<String>, seed: &str) -> String {
    let mut name = seed.to_owned();
    for n in 2.. {
        if used.insert(name.clone()) {
            break;
        }
        name = format!("{seed}-{n}")
    }
    name
}

impl Project {
    pub fn adopt(&mut self, card: Card, g: &Graph, args: &Args) -> Result<Value> {
        let doc = g.doc;
        let path = &g.path;
        let scope = args.get("scope").unwrap_or("node");
        if !matches!(scope, "node" | "subtree") {
            return Err(Failure::usage("--scope は node または subtree です。"));
        }
        let apply = args.flag("apply");
        let display_id = args.get("display-id").map(str::trim);
        let targets = ["reference", "selector", "dom-path"]
            .iter()
            .filter_map(|k| {
                args.get(k)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(|v| (*k, v))
            })
            .collect::<Vec<_>>();
        let (key, lookup) = targets.first().copied().unwrap_or(("", ""));
        let mut response = json!({"schemaVersion":SCHEMA,"applied":false,"changed":false,"dryRun":!apply,"path":display(path),
            "scope":scope,"targetReference":lookup,"adoptedReferences":[]});
        let reject = |code: &str, msg: &str, id: Option<&str>| {
            let mut out = response.clone();
            let mut diagnostics = g.diagnostics.clone();
            diagnostics.insert(0, error(code, msg, path, id));
            out["graph"] = g.data(&[]);
            out["graph"]["diagnostics"] = json!(diagnostics);
            out["diagnostics"] = json!(diagnostics);
            if code == "adoption-apply-requires-snapshot-reference" {
                out["targetReference"] = json!(args.get("reference").unwrap_or("").trim())
            }
            Failure::response(out)
        };
        if apply
            && !args
                .get("reference")
                .is_some_and(|r| r.trim().starts_with("ogref-session:adoption:"))
        {
            return Err(reject(
                "adoption-apply-requires-snapshot-reference",
                "applyには同じscope/display IDで実行した直前のdry-runが返すadoption proposal targetReferenceを--referenceで指定してください。",
                None,
            ));
        }
        if targets.len() != 1 {
            return Err(reject(
                "invalid-adoption-target",
                "adopt targetはreference、selector、domPathのいずれか1つで指定してください。",
                None,
            ));
        }
        if display_id == Some("") {
            return Err(reject(
                "invalid-adoption-display-id",
                "--display-idには空でない値が必要です。",
                None,
            ));
        }
        let identity =
            display_id.map_or_else(|| "none".to_string(), |s| format!("value:{}:{s}", s.len()));
        let signature = stable(&format!(
            "adoption-proposal:v1|document-content-hash:{}|scope:{scope}|display-id:{identity}",
            stable(doc.raw)
        ));
        let proposal = |i: usize| {
            format!(
                "{}:{signature}",
                doc.session_ref(i)
                    .replacen("ogref-session:node:", "ogref-session:adoption:", 1)
            )
        };
        let matches = doc
            .elements
            .iter()
            .enumerate()
            .filter_map(|(i, e)| {
                let ok = match key {
                    "reference" if lookup.starts_with("ogref-session:adoption:") => {
                        lookup == proposal(i)
                    }
                    "reference" => lookup == g.refs[i] || lookup == doc.session_ref(i),
                    "selector" => e.selector.as_deref() == Some(lookup),
                    _ => lookup == e.path,
                };
                ok.then_some(i)
            })
            .collect::<Vec<_>>();
        if matches.len() != 1 {
            if key == "reference" && lookup.starts_with("ogref-session:adoption:") {
                return Err(reject(
                    "stale-adoption-proposal",
                    "adoption proposalは現在のdocument/sourceまたはscope/display IDと一致しません。dry-runを再実行してください。",
                    None,
                ));
            }
            if key == "reference" && lookup.starts_with("ogref-session:") {
                return Err(reject(
                    "stale-node-reference",
                    "session node referenceは現在のsource range/content hashと一致しません。graphを再取得してください。",
                    None,
                ));
            }
            return Err(reject(
                if matches.is_empty() {
                    "missing-adoption-target"
                } else {
                    "ambiguous-adoption-target"
                },
                "adopt targetを一意に解決できません。",
                None,
            ));
        }
        let first = matches[0];
        let target = &doc.elements[first];
        let last = if scope == "subtree" {
            target.subtree_end
        } else {
            first + 1
        };
        let mut ids = doc
            .elements
            .iter()
            .map(|e| e.id().to_owned())
            .collect::<HashSet<_>>();
        let mut keys = doc
            .elements
            .iter()
            .map(|e| e.key().to_owned())
            .collect::<HashSet<_>>();
        if let Some(s) = display_id
            && target.id().is_empty()
            && ids.contains(s)
        {
            return Err(reject(
                "duplicate-data-og-id",
                &format!("data-og-id \"{s}\" は既に存在します。"),
                Some(s),
            ));
        }
        let mut patches = Vec::new();
        for i in first..last {
            let el = &doc.elements[i];
            if el.data("data-og-internal-id").is_some_and(|a| a.unresolved) {
                return Err(reject(
                    "unresolved-data-og-internal-id-character-reference",
                    "data-og-internal-idにsemantic valueを確定できないHTML character referenceがあります。既存参照を保護するためadoptを中止しました。",
                    (!el.id().is_empty()).then(|| el.id()),
                ));
            }
            let hash = stable(&doc.raw[el.range()]);
            let preferred = display_id.filter(|_| i == first);
            if el.id().is_empty()
                && (preferred.is_some() || el.key().is_empty() && el.selector.is_none())
            {
                let generated = format!("{}-{}", el.tag, &hash[..7.min(hash.len())]);
                let id = unused(&mut ids, preferred.unwrap_or(&generated));
                patches.push(el.patch_attr(doc.raw, "data-og-id", Some(&id))?);
            }
            if el.key().is_empty() {
                let key = unused(
                    &mut keys,
                    &stable(&format!("adopt|{}|{}|{hash}", doc.url, el.path)),
                );
                patches.push(el.patch_attr(doc.raw, "data-og-internal-id", Some(&key))?);
            }
        }
        let html = patched(doc.raw, patches)?;
        let candidate = Document::parse(&html, path);
        let graph = Graph::new(self, card, &candidate, &[])?;
        let changed = html != doc.raw;
        let write = apply && changed && !failed(&graph.diagnostics);
        response["applied"] = json!(write);
        response["changed"] = json!(changed);
        response["targetReference"] = json!(proposal(first));
        response["adoptedReferences"] = json!(
            (first..last)
                .filter(|&i| candidate.stable_key(i))
                .map(|i| &graph.refs[i])
                .collect::<Vec<_>>()
        );
        response["graph"] = graph.data(&[]);
        response["diagnostics"] = json!(graph.diagnostics);
        if changed {
            response["diff"] = diff(path, doc.raw, &html)
        }
        if write {
            self.stage(path, Some(html.into_bytes()))?
        }
        Ok(response)
    }
}
