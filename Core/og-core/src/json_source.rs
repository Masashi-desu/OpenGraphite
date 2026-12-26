//! Preserve the surrounding JSON source when editing project and locale data.
//! RawValue borrows slices of the parsed text. We only replace changed values
//! (or the collection whose members were added or removed).
use super::*;
use serde_json::value::RawValue;

pub(super) fn create(value: &Value) -> Result<Vec<u8>> {
    let mut encoded = serde_json::to_vec_pretty(value)?;
    encoded.push(b'\n');
    Ok(encoded)
}

pub(super) fn update(bytes: &[u8], value: &Value) -> Result<Vec<u8>> {
    if bytes.is_empty() {
        return create(value);
    }
    let source = std::str::from_utf8(bytes).map_err(|_| "JSON は UTF-8 で保存してください。")?;
    let old: Value = serde_json::from_str(source)?;
    if old == *value {
        return Ok(bytes.to_vec());
    }
    let raw: &RawValue = serde_json::from_str(source)?;
    let mut editor = Editor {
        source,
        patches: Vec::new(),
    };
    editor.edit(raw, &old, value)?;
    let next = html::patched(source, editor.patches)?;
    if serde_json::from_str::<Value>(&next)? != *value {
        return Err("JSON の編集結果と保存予定のデータが一致しません。".into());
    }
    Ok(next.into_bytes())
}

struct Editor<'a> {
    source: &'a str,
    patches: Vec<html::Patch>,
}
impl Editor<'_> {
    fn edit(&mut self, raw: &RawValue, old: &Value, next: &Value) -> Result<()> {
        if old == next {
            return Ok(());
        }
        let text = raw.get();
        let offset = text.as_ptr() as usize - self.source.as_ptr() as usize;
        match (old, next) {
            (Value::Object(a), Value::Object(b))
                if a.len() == b.len() && a.keys().all(|k| b.contains_key(k)) =>
            {
                let children: BTreeMap<String, &RawValue> = serde_json::from_str(text)?;
                for (k, child) in children {
                    self.edit(child, &a[&k], &b[&k])?;
                }
                return Ok(());
            }
            (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
                let children: Vec<&RawValue> = serde_json::from_str(text)?;
                for (i, child) in children.into_iter().enumerate() {
                    self.edit(child, &a[i], &b[i])?;
                }
                return Ok(());
            }
            _ => {}
        }
        let multiline = text.contains('\n') || text.len() == 2 && self.source.contains('\n');
        let line = if self.source.contains("\r\n") {
            "\r\n"
        } else {
            "\n"
        };
        let indent = self.source[..offset]
            .rsplit('\n')
            .next()
            .unwrap_or_default();
        let indent = &indent[..indent.len() - indent.trim_start().len()];
        let mut replacement = if multiline {
            let expanded = serde_json::to_string_pretty(next)?;
            expanded.replace('\n', &format!("{line}{indent}"))
        } else {
            serde_json::to_string(next)?
        };
        // For the common append operation keep the preceding entries exactly,
        // including their own key order, spacing, escapes and numeric spelling.
        if let (Some(before), Some(after)) = (old.as_array(), next.as_array())
            && !before.is_empty()
            && after.starts_with(before)
        {
            let children: Vec<&RawValue> = serde_json::from_str(text)?;
            let last = children.last().unwrap().get();
            let end = last.as_ptr() as usize + last.len() - text.as_ptr() as usize;
            let extra: Vec<&RawValue> = serde_json::from_str(&replacement)?;
            let start = extra[before.len()].get().as_ptr() as usize - replacement.as_ptr() as usize;
            let separator = &replacement[..start];
            let comma = separator.rfind(',').ok_or("配列要素の位置が不正です。")?;
            replacement = format!("{}{}", &text[..end], &replacement[comma..]);
        }
        self.patches
            .push((offset..offset + text.len(), replacement));
        Ok(())
    }
}
