use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default)]
pub struct Args {
    pub command: String,
    pub project: Option<String>,
    pub options: BTreeMap<String, Vec<String>>,
    pub flags: BTreeSet<String>,
}

impl Args {
    pub fn parse(argv: &[String]) -> Result<Self> {
        let mut args = Self::default();
        let mut iter = argv.iter();
        let mut words = Vec::new();
        while let Some(a) = iter.next() {
            if let Some(flag) = a.strip_prefix("--") {
                if matches!(
                    flag,
                    "json"
                        | "apply"
                        | "allow-duplicate-path"
                        | "delete-file"
                        | "overwrite"
                        | "full-page"
                        | "web-fonts"
                        | "product-ui"
                        | "force"
                        | "dry-run"
                        | "details"
                ) {
                    args.flags.insert(flag.into());
                } else {
                    let v = iter
                        .next()
                        .ok_or_else(|| Failure::usage(format!("Missing value for --{flag}")))?;
                    args.options.entry(flag.into()).or_default().push(v.clone());
                }
            } else {
                words.push(a.clone());
            }
        }
        if !matches!(
            words.join(" ").as_str(),
            "contract get"
                | "project create"
                | "project current"
                | "engine list"
                | "engine install"
                | "engine remove"
        ) {
            args.project = words.pop();
        }
        args.command = words.join(" ");
        Ok(args)
    }

    pub fn new(command: &str) -> Self {
        Self {
            command: command.into(),
            ..Self::default()
        }
    }
    pub fn set(&mut self, key: &str, value: impl Into<String>) {
        self.options.insert(key.to_string(), vec![value.into()]);
    }
    pub fn flag(&self, name: &str) -> bool {
        self.flags.contains(name)
    }
    pub fn get(&self, name: &str) -> Option<&str> {
        self.all(name).first().map(String::as_str)
    }
    pub fn all(&self, name: &str) -> &[String] {
        self.options
            .get(name)
            .map(Vec::as_slice)
            .unwrap_or_default()
    }
    pub fn need(&self, name: &str) -> Result<&str> {
        self.get(name)
            .ok_or_else(|| Failure::usage(format!("Missing required option --{name}")))
    }
    pub fn float(&self, name: &str) -> Result<Option<f64>> {
        self.get(name)
            .map(|value| {
                value
                    .parse::<f64>()
                    .ok()
                    .filter(|v| v.is_finite())
                    .ok_or_else(|| Failure::usage(format!("--{name} には数値が必要です。")))
            })
            .transpose()
    }
    pub fn content(&self, name: &str, file: &str) -> Result<String> {
        if let Some(value) = self.get(name) {
            return Ok(value.into());
        }
        Ok(fs::read_to_string(self.need(file)?)?)
    }
    pub fn target(&self) -> Result<(&str, bool)> {
        match (self.get("page-id"), self.get("component-id")) {
            (Some(s), None) => Ok((s, false)),
            (None, Some(s)) => Ok((s, true)),
            _ => Err(Failure::usage(
                "--page-id または --component-id の一方が必要です。",
            )),
        }
    }
}
