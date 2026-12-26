# OpenGraphite Canvas Annotation Specification

この文書は、OpenGraphite のキャンバス前面へ配置する付箋と手書き注釈の正本仕様です。注釈はデザイン成果物ではなく、利用者のメモ、レビュー資料、AI へ渡すマルチモーダル指示として扱います。永続化先は `.ogp` だけであり、HTML、companion CSS、`OpenGraphite.css` の内容やブラウザ表示には影響させません。

## Scope

キャンバス注釈は次の 2 種類を扱います。

- `stickyNote`: プレーンテキスト、背景色、文字色を持つ付箋。
- `ink`: マウスまたはスタイラスから得た点列、筆圧、傾き、線色、基準線幅を持つ手書き。

注釈は個別 page / component HTML の一部ではありません。Pages セグメントでは Chapter 全体、Components セグメントでは Collection 全体に属し、そのグループの page / component card より前面へ重ねて表示します。

## Source Of Truth And Ownership

注釈の正本は `.ogp` の次の配列です。

- Pages キャンバス: `chapters[].annotations[]`
- Components キャンバス: `collections[].annotations[]`

`chapters[].pages[].canvas` と `collections[].components[].canvas` は各 HTML card の配置を担い、注釈本体は保持しません。注釈を page / component ごとに複製したり、DOM node、`data-og-*`、companion CSS rule として保存したりしてはいけません。

配列が存在しない既存 `.ogp` は空配列として読み込みます。空の `annotations` は保存時に省略できます。

## JSON Schema

### Sticky Note

```json
{
  "internalID": "note-alpha",
  "kind": "stickyNote",
  "frame": { "x": 40, "y": 60, "width": 240, "height": 160 },
  "text": "リリース前に確認",
  "backgroundColor": "#FFE88A",
  "textColor": "#231F14"
}
```

### Ink

```json
{
  "internalID": "ink-beta",
  "kind": "ink",
  "frame": { "x": 320, "y": 80, "width": 90, "height": 48 },
  "strokes": [
    {
      "points": [
        { "x": 0, "y": 1, "pressure": 0.4, "tiltX": 0.1, "tiltY": -0.1 },
        { "x": 36, "y": 24, "pressure": 0.75, "tiltX": 0.2, "tiltY": -0.2 }
      ],
      "color": "#FF4D67",
      "lineWidth": 3.5,
      "inputDevice": "pen"
    }
  ]
}
```

共通フィールド:

- `internalID` はプロジェクト内で一意な不透明 ID。空の値や重複は登録時に拒否する。
- `kind`: `stickyNote` または `ink`。
- `frame` はキャンバスの座標で表した外接矩形。許容範囲は `x` / `y` が ±1,000,000、`width` / `height` が 1 から 1,000,000。

`stickyNote` 固有フィールド:

- `text`: 付箋のプレーンテキスト。HTML として解釈しない。
- `backgroundColor`: 付箋背景色。既定値は `#FFE88A`。
- `textColor` の既定値は `#231F14`。
- `fontSize` は文字サイズ。8〜128 px、既定値は 16 px。

`ink` 固有フィールド:

- `strokes`: 手書きストローク配列。
- `points`: 注釈 `frame` の左上を原点とする点列。各 X / Y は `-1,000,000...1,000,000` に正規化する。
- `pressure`: 0 から 1 へ正規化した筆圧。未指定時は 1。
- `tiltX` / `tiltY` はペンの傾き。−1 から 1 の範囲で記録する。
- `color` は線色。新規作成時はペンの色を使用する。
- `lineWidth` は筆圧を掛ける前の線幅。0.1〜256。ツールの既定値は 3。
- `inputDevice` は `mouse`、`pen`、`touch` のいずれか。消しゴム操作は新しい線を保存せず、既存の点列を編集する。

保存時は種別固有 payload だけを出力します。`stickyNote` に `strokes` を、`ink` に `text` / `backgroundColor` / `textColor` を書き出しません。

## Canonical World Coordinates

Chapter / Collection のキャンバスは左上原点です。X は右方向、Y は下方向へ増え、page / component の `canvas.x` / `canvas.y` と注釈の `frame.x` / `frame.y` は同じ world 座標系を共有します。キャンバス左上より外側へ置けるため、負の座標も有効です。

注釈 `frame` は world 座標、ink の各 point は frame-local 座標です。点の world 座標は次で求めます。

```text
worldX = annotation.frame.x + point.x
worldY = annotation.frame.y + point.y
```

pan、zoom、ウィンドウ位置、WebView 内の座標、page title card の表示オフセットは表示上の変換にすぎず、`.ogp` へ保存しません。入力時は表示 local 座標を canonical world 座標へ戻し、描画時は world 座標から現在の Canvas local 座標へ変換します。

## Front Layer Rendering

キャンバスはページや部品、参照を描いた上に Chapter / Collection の注釈を表示します。手書きは付箋の下、同じ種類は配列順に重ねます。注釈はページの DOM や Layers の HTML ノードには含めません。

この前面レイヤーは次のツール入力を受けます。

- Select: 付箋または手書きの実線を一件選択し、移動、削除、typed reference のコピーを行う。
- Sticky Note: クリックした world 座標へテキスト編集可能な付箋を追加する。
- Pen はマウスまたは対応するスタイラスの入力を記録する。
- Eraser は丸端の消しゴム軌跡に触れた線だけを消す。付箋や HTML カードは削除しない。
- Lasso: 自由曲線を閉じた多角形として扱い、交差する付箋と手書きを複数選択する。

Lasso は付箋を表示矩形、手書きを保存済みの実点・実線分と筆圧込みの表示線幅で判定します。手書きの外接矩形に空白が含まれていても、表示される実線と交差しない限り選択しません。自己交差する自由曲線も、3点以上の非共線な閉多角形として奇偶規則で扱いますが、クリック時の微小な手ぶれは選択操作として受理しません。複数選択状態は editor の一時状態であり `.ogp` へ保存しません。選択集合の移動または削除を実行したときだけ、対象 Chapter / Collection の `annotations` を一度の atomic write で更新します。選択集合の typed reference は Canvas 配列順の改行区切りでコピーできます。

付箋をダブルクリックして本文を入力するか、選択して Inspector から本文、文字サイズ、色、位置を変更します。入力途中の本文はキャンバスに一時表示します。選択した注釈の「参照 ID をコピー」で、下記の `annotation get` に渡せる ID を取得できます。

## Undo And Redo

付箋の入力確定、線の追加、移動、サイズ変更、一筆の部分消去、削除はそれぞれ一つの履歴です。なげわによる選択は履歴に含めず、選択集合を移動・削除したときに記録します。HTML やガイドと同じ時系列で Undo / Redo できます。

保存と履歴適用の前に `.ogp` を再照合します。競合を検出した場合は外部の内容を保護します。Undo 後に新しい操作を確定した場合、先の Redo 分岐を取り除きます。

## Sidecar And Tablet Events

Mac は [CanvasWindow.swift](../../App/Sources/Host/CanvasWindow.swift) で、ペンまたは消しゴムを選んでキャンバス内で始めた接触を扱います。マウスのタブレットサブタイプと `tabletPoint` の両方から受け取ります。デバイス ID と時刻、位置を照合して別機器の点や重複を除き、タブレットの接近通知で消しゴム側を区別します。`changeMode` でペンと部分消去を切り替えます。通常のマウスでは筆圧を 1 とします。

Windows では WebView2 の Pointer Events を使い、機器から届いた筆圧と傾き、消しゴムボタンを処理します。両方とも [Client/tools.js](../../Client/tools.js) で座標を戻し、同じ入力処理で描きます。試験に使う合成イベントと、実機での入力確認は区別します。

消しゴム径は画面上 8 CSS px で、倍率に応じてキャンバス上の半径を求めます。`og-core/src/ink.rs` は筆圧を含めた線幅と丸端の軌跡の交差を使って線分を分けます。残った点列は同じ ID の注釈へ戻し、すべて消えた場合に注釈を削除します。

## CLI And MCP Access

注釈の agent interface は読み取り専用です。書き換えは OpenGraphite app の Canvas 操作が担います。

```bash
ogkiln annotation list <project.ogp|current> --chapter-id <chapter-id> --json
ogkiln annotation list <project.ogp|current> --collection-id <collection-id> --json
ogkiln annotation get <project.ogp|current> --chapter-id <chapter-id> --id <annotation-internal-id> --json
ogkiln annotation get <project.ogp|current> --id ogref:annotation:<pages|components>:<container-internal-id>:<annotation-internal-id> --json
```

`annotation list` は `--chapter-id` または `--collection-id` のどちらか一方を必須とし、点列を展開しない `frame`、付箋本文、色、`strokeCount`、`pointCount` を返します。`annotation get` は raw `internalID` の場合にコンテナ selector を必要とし、typed annotation reference の場合は selector を省略して完全な stroke / point payload を取得できます。

typed reference は次の形式です。

```text
ogref:annotation:pages:<chapterInternalID>:<annotationInternalID>
ogref:annotation:components:<collectionInternalID>:<annotationInternalID>
```

`project inspect` の Chapter / Collection summary は `annotationCount` を返します。

MCP は同じ `ogkiln` 経路を次の tool として公開します。

- `list_canvas_annotations` → `annotation list`
- `get_canvas_annotation` → `annotation get`

MCP の `chapterID` / `collectionID` 排他規則、raw / typed ID の解決規則、JSON payload は CLI と同一です。

## Screenshots

```bash
ogkiln screenshot canvas <project.ogp|current> --output <png> [--chapter-id <chapter-id>|--collection-id <collection-id>]
```

`screenshot canvas` と MCP の `screenshot_canvas` は Chapter または Collection を一つ選べます。省略時は Sidebar に表示する最初の Chapter を使います。対象カード、参照、全手書き、全付箋の順に合成します。`Client/marks.js` をアプリの描画と CLI の撮影で共有します。

エンジンの指定と画像寸法の制約は [CLI](OgkilnCLI.md#screenshot-commands) に従います。

`screenshot page` / `screenshot node` は個別 HTML source の画像であり、Chapter / Collection 全体に属する注釈を含めません。マルチモーダル指示として HTML と注釈を同時に渡す場合は `screenshot canvas` を使います。

## HTML, CSS, Runtime, And Build Isolation

注釈の追加、編集、移動、削除は `.ogp` だけを更新し、対象 HTML、同名 companion CSS、`OpenGraphite.css`、locale resource、runtime script の byte 列を変更しません。

ブラウザで直接開く HTML と runtime 展開結果には注釈を表示しません。`ogkiln build` も annotation payload を component 展開や asset 生成の入力に使わず、入力 `.ogp` manifest 自体を公開 asset としてコピーせず、生成 HTML / CSS へ付箋本文、色、stroke、annotation ID を注入しません。同じ Web source からは、注釈の有無にかかわらず同じ公開 HTML / CSS が生成されます。

`OpenGraphite.contract.json` は HTML / CSS 編集契約であるため、`.ogp` 専用 annotation schema を追加しません。

## Manual Sidecar Acceptance

自動テストは schema、座標変換、筆圧線幅、永続化、CLI/MCP、PNG 合成を検証できますが、Sidecar と実機 Apple Pencil の event delivery は検証できません。リリース前に対応 Mac / iPad / Apple Pencil を使い、少なくとも次を手動確認します。

1. iPad を Sidecar で接続し、iPad 側に表示した OpenGraphite で Pen tool を選ぶ。
2. Chapter と Collection の各 Canvas で Pencil 描画が pointer 移動ではなく ink として追従し、pen-up 後も残る。
3. 強弱を付けた線で描画幅が変わり、Pencil を傾けた sample を `annotation get` すると `inputDevice: "pen"`、0...1 の `pressure`、`tiltX` / `tiltY` が得られる。
4. Pen tool の mode change または eraser 入力が Eraser tool と同じ部分消去として働き、付箋や HTML card を誤って削除しない。Pencil を proximity 内に置いたまま Mac の mouse / trackpad で Pen tool を使った場合は `inputDevice: "mouse"` になり、eraser mode 中でも既存 ink を削除しない。
5. Eraser tool を Mac の mouse / trackpad と Sidecar の Pencil の両方で使い、筆圧や zoom を変えても画面上 8 pt の丸端軌跡で、不可視余白を伴わず可視 ink に触れた部分だけが消える。線の中央を横切ると同じ annotation / `internalID` 内の前後 fragment に分かれ、重なった複数 ink はすべて部分消去され、全消去した ink だけ annotation 自体が削除される。drag 中は結果が preview され、pen-up で `.ogp` が1回だけ保存される一方、実線から離れた外接矩形内の空白、付箋、HTML card は保持する。
6. Lasso tool で複数の付箋と手書きを囲み、選択枠が表示され、Select tool へ切り替えた後も選択全体を同じ差分で移動・削除できる。手書きの外接矩形内の空白だけを囲んだ場合は選択しない。
7. `.ogp` を閉じて開き直しても注釈が同じ world 位置に残り、pan / zoom 後にも page / component card との相対位置が変わらない。
8. `annotation list|get` と `screenshot canvas` で同じ内容を確認できる。
9. 操作前後の HTML / CSS が変更されず、`ogkiln build` の公開 HTML / CSS に注釈内容が現れない。
10. 付箋の追加・本文編集・移動・削除、手書き追加、消しゴムによる部分消去をそれぞれ `⌘Z` で戻し、`⇧⌘Z` で同じ `.ogp` 状態へ進められる。消しゴムの一筆は途中の sample 数によらず一回で戻る。

OS、Sidecar、Apple Pencil の設定によって pressure / tilt / mode-change event の配送差があるため、未配送の場合は OpenGraphite の保存値だけでなく macOS の Sidecar 接続状態と Pencil 設定も切り分けます。
