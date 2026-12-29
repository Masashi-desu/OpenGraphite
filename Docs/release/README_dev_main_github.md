# dev から main への反映と公開

変更は `dev` で検証し、CI が成功した同じコミットを `main` に fast-forward します。Web サイトの公開とアプリのリリースはそれぞれ次の条件で判定します。

| 変更内容 | GitHub Pages | アプリのタグ・GitHub Release・DMG の検証 |
|---|---|---|
| 公開ファイルだけが変わる | 更新 | 省略 |
| 教材や内部実装だけが変わり、公開出力は同じ | 維持 | 省略 |
| アプリのバージョンまたはビルド番号だけが変わる | 維持 | 必須 |
| 公開出力とアプリのバージョン情報がともに変わる | リリース検証後に更新 | 必須 |

## GitHub Pages への公開

公開先は [OpenGraphite](https://masashi-desu.github.io/OpenGraphite/) です。リポジトリの Settings → Pages で Source を GitHub Actions に設定し、環境 `github-pages` のデプロイを `main` ブランチに限定します。ワークフローは [release.yml](../../.github/workflows/release.yml) です。手動実行、プルリクエスト、`dev` の push ではサイトを公開しません。

### 通常の更新

1. `npm run pages` で公開用の表示を確認し、`./Scripts/quality_gate.sh` を実行します。
2. 査読済みの変更を `dev` にコミットし、`git push origin dev` の macOS と Windows の CI が成功するまで待ちます。
3. 以下のコマンドで反映先を確認します。アプリのバージョン情報が変わる場合は、下記のアプリリリース手順でタグと公開済み DMG を準備します。

```sh
git fetch origin main dev
BASE_REF=origin/main HEAD_REF=HEAD REQUIRE_HEAD_REF=origin/dev \
  ./Scripts/release/github/check_release_branch_policy.sh --allow-unchanged-version
```

4. `git push origin HEAD:main` で同じコミットを反映し、[Actions](https://github.com/Masashi-desu/OpenGraphite/actions/workflows/release.yml) から結果を確認します。両 OS のテストとブランチ検証が成功し、公開先に差分があるときだけデプロイします。

### 差分の判定と再試行

macOS で検証した `ogkiln` を使い、`npm run pages -- --output <空のディレクトリ>` で 3 ページと配信用の資源を生成します。教材を除外し、日英の翻訳を絞り込んだ後、公開ファイルのパスと SHA-256 をパス順に `site.sha256` に記録します。一覧自身、作業ディレクトリ、日時、コミット ID は含めません。

[公開中の一覧](https://masashi-desu.github.io/OpenGraphite/site.sha256) が 404 の初回、または一覧が異なる場合に、書き出したディレクトリだけをアップロードします。ファイルの削除、改名、CLI の変更で生じる HTML の差分も検出できます。比較元は実際の公開先なので、前のデプロイが失敗していても次の push で再判定できます。通信失敗や 403、5xx ではデプロイを止めます。

ローカルで同じ判定を試すには次を実行します。出力先は毎回空のディレクトリを指定します。

```sh
site="$(mktemp -d)"
npm run pages -- --output "$site"
(cd "$site" && shasum -a 256 --check site.sha256)
./Scripts/release/github/check_pages.sh "$site" https://masashi-desu.github.io/OpenGraphite/
```

`changed=false` の場合はデプロイのスキップが正常です。通信障害などで公開が途中で止まった場合は、対象コミットが引き続き両ブランチの先頭であることを確認し、該当する `main` の push のワークフロー全体を再実行します。

## アプリのリリース

アプリリリース時のみ以下の手順を追加します。DMG と Windows の zip は Git 管理に含めません。CI はアプリの署名、公証、リリース作成を行いません。DMG はローカル環境で署名・公証し、`dev` のコミットを対象に作成した GitHub Release へアップロードします。

## バージョンと互換性

`project.yml` の `MARKETING_VERSION` と `CURRENT_PROJECT_VERSION` をアプリリリースバージョンの正本にします。現在のリリースバージョンは `0.1.0(1)` です。

PATCH、MINOR のバージョンアップデートでは互換性が維持されます。ただし PATCH の修正でやむを得ない場合は互換性を壊すことがあります。MAJOR アップデートは最適化のために互換性を犠牲にすることがあります。

メジャーバージョンが `0` の間は初期開発期間として互換性は常に無視され、最適化のために開発されます。初期開発期間は軽微な仕様変更を PATCH としてリリースします。

ビルド番号はアプリのリリース時に 1 だけ増やします。バージョンを変更してから戻した履歴や、複数回バージョンを変更した履歴は、通常の更新にもアプリのリリースにも使えません。

## 前提

- `project.yml` の `MARKETING_VERSION` と `CURRENT_PROJECT_VERSION` をリリースバージョンの正本にする
- `CURRENT_PROJECT_VERSION` は `main` より 1 だけ大きい整数にする
- リリースタグは `v<MARKETING_VERSION>(<CURRENT_PROJECT_VERSION>)` 形式にする
- GitHub CLI (`gh`) で release 作成・asset upload ができる権限を持つ account に認証しておく
- 実プロジェクトの DMG 名が `OpenGraphite-<MARKETING_VERSION>.dmg` 以外になる場合は、Repository variables の `RELEASE_APP_NAME` で上書きする

## 1. ブランチ差分を確認する

```sh
git fetch origin --tags
BASE_REF=origin/main HEAD_REF=HEAD ./Scripts/release/github/check_release_branch_policy.sh
```

`Release branch policy OK` が出ることを確認します。このチェックと `publish_local_release.sh` はバージョン変更を必須とします。

- `dev` が `main` から fast-forward 可能であること
- `dev` と `main` の間にリリースバージョン変更が 1 回だけあること
- `CURRENT_PROJECT_VERSION` が `main` より 1 だけ大きいこと

## 2. dev を push して CI を通す

リリース対象のコード、設定、ドキュメント、バージョン変更を `dev` に commit します。DMG は Git 管理に含めません。

```sh
git push origin dev
```

GitHub Actions で同じ `dev` commit の 2 件が成功したことを確認します。

- `Quality gate` は macOS で `./Scripts/quality_gate.sh` を実行します。Rust、Swift Testing、CLI、MCP、教材、同一ソースからの UI 生成、WKWebView による画面取得を含みます。
- `Windows x64 build and portable tests` は `windows-2025` 上で Rust のテスト、MSVC による実行ファイルと検証用 zip の作成、`Windows/verify.py` の非対話試験を実行します。Windows のデスクトップ操作と任意エンジンの確認は [Windows の手順](../../Windows/README.md) で個別に実施し、実行環境と結果を記録します。

## 3. DMG を dist に作成する

ローカル環境の `.env` に Developer ID と公証 credential を設定してから実行します。

```sh
./Scripts/release_dmg.zsh --output-dir dist
```

署名、公証、DMG 作成まで完了すると `dist/OpenGraphite-<MARKETING_VERSION>.dmg` が作成されます。DMG 作成と公証の詳細は `Docs/release/README_local_DMG.md` を参照してください。

## 4. dev commit から GitHub Release を作成する

`main` push 時の GitHub Actions は CI 上で DMG を再ビルド・署名・公証・upload しません。ローカルで署名・公証・実機検証まで終えたファイルを、Git 管理に含めずに GitHub Release asset として公開します。

`Scripts/release/github/publish_local_release.sh` は、現在の `dev` commit が `origin/dev` と一致していること、`dev` が `main` より build number で 1 だけ先行していること、release tag / GitHub Release が未作成であることを確認してから、GitHub Release と DMG asset を作成します。

```sh
./Scripts/release/github/publish_local_release.sh
```

DMG 名が既定と異なる場合は明示します。

```sh
./Scripts/release/github/publish_local_release.sh --dmg dist/OpenGraphite-<MARKETING_VERSION>.dmg
```

この手順では `dist/*.dmg` を `git add -f` しません。

## 5. main へ反映する

GitHub Release 作成後、同じ `dev` commit を `main` に fast-forward します。

```sh
git push origin HEAD:main
```

`.github/workflows/release.yml` は `main` への push を検知し、次を実行します。

1. push 後の `main` が `origin/dev` と同じコミットであることを検証する
2. branch policy とバージョン差分を検証し、どちらのバージョン項目にも変更がなければ以降のアプリ検証を省略する
3. `v<MARKETING_VERSION>(<CURRENT_PROJECT_VERSION>)` の tag が `main` と同じ commit を指すことを検証する
4. 同じ tag の GitHub Release が存在し、draft ではないことを検証する
5. `OpenGraphite-<MARKETING_VERSION>.dmg` が Release asset として存在することを検証する

CI が署名・公証済み DMG を作成して release する方式は将来候補です。採用する場合は、個人 credential を使わず、専用証明書と GitHub Environment secret を用意したうえで別途 workflow を改訂します。

## 手動実行

GitHub Actions の `workflow_dispatch` から手動実行する場合は、通常は既定値のままで構いません。

- `base_ref`: `origin/main`
- `head_ref`: `origin/dev`

特定コミットを検証したい場合だけ SHA や tag を指定します。差分のない同一コミット同士の比較はエラーになります。

## 失敗時の基本方針

`publish_local_release.sh` または `gh release create` の途中で失敗した場合は、GitHub の Releases と Tags を確認します。asset upload 途中の release や tag が残っている場合は、同じ `v<MARKETING_VERSION>(<CURRENT_PROJECT_VERSION>)` の release/tag を削除してから再実行してください。

アプリのリリース時に `main` push 後の CI が release policy で失敗した場合は、次を確認します。

1. `origin/main` と `origin/dev` が同じ commit か
2. release tag がその commit を指しているか
3. GitHub Release が draft ではないか
4. `OpenGraphite-<MARKETING_VERSION>.dmg` が Release asset として存在するか
