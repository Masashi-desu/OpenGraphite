//! Validate the CLI boundary before opening a project, taking a screenshot or
//! invoking an engine. Internal editor requests use their own typed operations.
use og_core::{Args, Failure};

fn accepts(command: &str, option: &str) -> bool {
    if option == "json" {
        return true;
    }
    let target = matches!(option, "page-id" | "component-id");
    let group = matches!(option, "chapter-id" | "collection-id");
    let frame = matches!(
        option,
        "x" | "y" | "width" | "height" | "name" | "preview-mock" | "preview-placement-mock"
    );
    if let Some(action) = command
        .strip_prefix("project page ")
        .or_else(|| command.strip_prefix("project component "))
    {
        let page = command.starts_with("project page ");
        if option == if page { "page-id" } else { "component-id" } {
            return true;
        }
        if matches!(action, "create" | "add")
            && (frame
                || option == "path"
                || option == if page { "chapter-id" } else { "collection-id" })
        {
            return true;
        }
        return match action {
            "add" => page && option == "allow-duplicate-path",
            "create" => matches!(
                option,
                "body-html" | "body-file" | "title" | "lang" | "stylesheet" | "overwrite"
            ),
            "document" => matches!(
                option,
                "lang" | "lang-source" | "lang-field" | "dir" | "dir-source" | "dir-field"
            ),
            "rename" => option == "path",
            "remove" => option == "delete-file",
            "place" => frame,
            _ => false,
        };
    }
    if command.starts_with("screenshot ")
        && matches!(
            option,
            "engine" | "web-fonts" | "language" | "theme" | "details" | "output"
        )
    {
        return true;
    }
    if command.starts_with("node ") && (target || option == "active-media") {
        return true;
    }
    match command {
        "project create" => matches!(option, "root" | "output"),
        "engine install" | "engine remove" => option == "engine",
        "annotation list" | "screenshot canvas" => group,
        "annotation get" => group || option == "id",
        "screenshot page" => target || matches!(option, "width" | "height" | "full-page"),
        "screenshot node" => target || matches!(option, "width" | "height" | "id" | "padding"),
        "build" => matches!(option, "output" | "product-ui"),
        "page graph" => target || option == "active-media",
        "design-token set" => matches!(option, "name" | "value"),
        "design-token remove" => option == "name",
        "locale-typography list" => target,
        "locale-typography set" => target || matches!(option, "locale" | "value"),
        "locale-typography remove" => target || option == "locale",
        "i18n inspect" => target || matches!(option, "locales" | "key"),
        "i18n recommend" => target || option == "locales",
        "i18n resource set" | "text variant set" => {
            target
                || matches!(option, "locale" | "key" | "value" | "text-file")
                || (command == "i18n resource set" && option == "expected")
        }
        "node query" => matches!(
            option,
            "capability" | "id-contains" | "type" | "role" | "tag" | "text-contains"
        ),
        "node adopt" => matches!(
            option,
            "selector" | "reference" | "dom-path" | "scope" | "display-id" | "apply" | "dry-run"
        ),
        "node get" | "node delete" | "node ungroup" => option == "id",
        "node style set" => matches!(option, "id" | "var" | "value"),
        "node style remove" => matches!(option, "id" | "var"),
        "node attr set" => matches!(option, "id" | "name" | "value"),
        "node attr remove" => matches!(option, "id" | "name"),
        "node icon set" => matches!(option, "id" | "library" | "name" | "source"),
        "node icon insert" => matches!(
            option,
            "id" | "library" | "name" | "source" | "icon-id" | "position" | "width" | "height"
        ),
        "node text set" => matches!(option, "id" | "value" | "text-file"),
        "node component insert" => matches!(option, "id" | "position" | "master" | "component"),
        "node html insert" => matches!(option, "id" | "html" | "html-file" | "position"),
        "node html replace" => matches!(option, "id" | "html" | "html-file"),
        "node rename" => matches!(option, "id" | "value"),
        "node group" => matches!(option, "id" | "member" | "name"),
        "node move" => matches!(option, "id" | "target" | "position"),
        "node copy" => matches!(option, "id" | "target" | "position" | "id-prefix"),
        _ => false,
    }
}

/// Reject ignored switches, especially accidental writes with --dry-run.
pub fn check(args: &Args) -> Result<(), Failure> {
    for key in args.flags.iter().chain(args.options.keys()) {
        if !accepts(&args.command, key) {
            return Err(Failure::usage(format!(
                "{} では --{key} を使用できません。ogkiln --help で引数を確認してください。",
                args.command
            )));
        }
    }
    for (key, values) in &args.options {
        if values.len() > 1
            && !matches!(
                key.as_str(),
                "active-media"
                    | "capability"
                    | "member"
                    | "preview-mock"
                    | "preview-placement-mock"
            )
        {
            return Err(Failure::usage(format!(
                "--{key} は一度だけ指定してください。"
            )));
        }
    }
    let provided = |key: &str| args.flag(key) || args.get(key).is_some();
    for (a, b) in [
        ("dry-run", "apply"),
        ("value", "text-file"),
        ("html", "html-file"),
        ("body-html", "body-file"),
    ] {
        if provided(a) && provided(b) {
            return Err(Failure::usage(format!(
                "--{a} と --{b} は同時に指定できません。"
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 論理名（日本語）: フラグと値の区別
    /// 概要: フラグの誤消費を防ぎ、明示した本文や CSS 変数名はそのまま保持する。
    #[test]
    fn switches_cannot_replace_missing_option_values() {
        // コンディション：値が必須の編集コマンドにフラグを渡す（Given）
        let parse = |line: &str| {
            Args::parse(
                &line
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>(),
            )
        };
        // 検証内容：値の省略、フラグ名を明示した本文と CSS 変数を解析する（When）
        let missing = parse("node text set a.ogp --value --dry-run");
        let literal = parse("node text set a.ogp --value=--dry-run --json").unwrap();
        let css = parse("node style set a.ogp --var --accent --value=#abc").unwrap();
        // 期待値：省略や不正なフラグだけを拒否し、文字列とスイッチを区別する（Then）
        assert!(missing.is_err());
        assert!(parse("validate a.ogp --json --json").is_err());
        assert!(parse("node adopt a.ogp --apply=false").is_err());
        assert_eq!(literal.get("value"), Some("--dry-run"));
        assert!(literal.flag("json") && !literal.flag("dry-run"));
        assert_eq!(css.get("var"), Some("--accent"));
        assert_eq!(css.get("value"), Some("#abc"));
        check(&literal).unwrap();
        check(&css).unwrap();
    }

    /// 論理名（日本語）: 複数条件や複数の対象を受け取る引数の互換性
    /// 概要: 繰り返し可能な値を順序どおり渡せることを確認する。
    #[test]
    fn repeatable_options_are_available() {
        // コンディション：複数の値を受け取るコマンドを用意する（Given）
        for (command, option) in [
            ("node query", "capability"),
            ("node get", "active-media"),
            ("node group", "member"),
            ("project page place", "preview-mock"),
            ("project component place", "preview-placement-mock"),
        ] {
            // 検証内容：同じオプションを異なる値で二度指定する（When）
            let argv = format!("{command} sample.ogp --{option} a --{option} b");
            let args = Args::parse(
                &argv
                    .split_whitespace()
                    .map(String::from)
                    .collect::<Vec<_>>(),
            )
            .unwrap();
            // 期待値：入力順で両方の値を参照できる（Then）
            check(&args).unwrap();
            assert_eq!(args.all(option), ["a", "b"]);
        }
    }

    /// 論理名（日本語）: ヘルプに記載した引数の互換性
    /// 概要: コマンドごとに公開しているオプションをすべて照合する。
    #[test]
    fn every_documented_option_is_accepted() {
        // コンディション：ヘルプから各コマンドの使用例を取り出す（Given）
        for usage in include_str!("help.txt")
            .lines()
            .filter_map(|line| line.strip_prefix("  ogkiln "))
        {
            if usage.starts_with('-') {
                continue;
            }
            // 検証内容：位置引数より前のコマンド名と長いオプション名を照合する（When）
            let command = usage
                .split_whitespace()
                .take_while(|word| !word.starts_with(['<', '[', '-']))
                .collect::<Vec<_>>()
                .join(" ");
            for part in usage.split("--").skip(1) {
                let key = part
                    .split(|c: char| !c.is_ascii_alphanumeric() && c != '-')
                    .next()
                    .unwrap();
                // 期待値：公開済みのオプションは使用できる（Then）
                assert!(accepts(&command, key), "{command} --{key}");
            }
        }
    }
}
