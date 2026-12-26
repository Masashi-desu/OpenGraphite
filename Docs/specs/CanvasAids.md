# OpenGraphite Canvas Aids Specification

この文書は、OpenGraphite.app のキャンバスに表示する Ruler、Guide、Grid の仕様です。3機能はデザイン成果物ではなく editor preview 補助として扱い、Guide の配置だけを共有可能な project metadata として `.ogp` に保存します。

## Scope

- Ruler: 有効なキャンバス領域の上端と左端へ固定表示する目盛り。
- Guide: 上または左の Ruler からキャンバスへドラッグして配置する補助線。
- Grid: キャンバス背景全体へ表示する格子。

これらは Normal / Flow キャンバスで使用します。単一 object または page card を表示する Focus preview には表示しません。

## Ownership And Persistence

Ruler、Guide、Grid の表示は OS ごとの利用者設定に保存します。ガイドの向きと位置だけをプロジェクトで共有します。

表示設定の key と既定値は次の通りです。

| Key | 対象 | 既定値 |
| --- | --- | --- |
| `ruler` | Ruler | `true` |
| `guides` | Guide | `true` |
| `grid` | Grid | `false` |
| `gridSize` | 吸着とグリッドの基本間隔 | `8` |

Guide は Pages では `chapters[].guides[]`、Components では `collections[].guides[]` に保存します。同じ project 内でも別 Chapter / Collection の Guide は共有しません。各要素は次の値を持ちます。

| Field | 内容 |
| --- | --- |
| `internalID` | `.ogp` 内で Guide を一意に指す不透明 ID |
| `orientation` | `vertical` または `horizontal` |
| `position` | 垂直 Guide の X または水平 Guide の Y world 座標 |

`guides` を省略した場合はガイドを表示しません。原稿を開いた時点では空配列を書き足しません。

CLI / MCP の project summary は Chapter / Collection ごとの `guideCount` を返します。個別 Guide の typed reference、canvas screenshot、page screenshot、node screenshot、standalone browser、static build の対象にはしません。

## Coordinates

`Client/viewport.js` で CSS ピクセルとキャンバスの座標を相互変換します。表示は `client = origin + world × zoom`、入力は `world = (client − origin) / zoom` です。原点と倍率はページ、注釈、ルーラー、グリッド、ガイドで共通です。`.ogp` の `canvas.x` と `canvas.y` はページ本体の左上を示します。

デバイスの表示倍率は線や文字を描くバッファの大きさに反映します。ルーラーの厚みは 21 CSS px で、上側は X 座標、左側は Y 座標を示します。左の数値を回転するときも中心を大目盛りの座標に揃えます。

## Ruler And Grid Density

大目盛りは 1、2、5 の十進倍から画面上 40 CSS px 以上の最小間隔を選び、5 等分します。グリッドの間隔はツールバーのグリッドを右クリックして 1〜256 に設定できます。表示が 8 CSS px 未満になる場合は倍数で点を間引きます。スナップの基準は元の設定値です。

Grid は WebView card より背面に描画します。Guide は位置合わせ対象を横断して確認できるよう card より前面に描画します。Ruler は Sidebar、Inspector、上部 window chrome を避けて固定し、canvas scroll には参加しません。

## Interaction

- 上 Ruler からドラッグすると垂直 Guide を作成します。
- 左 Ruler からドラッグすると水平 Guide を作成します。
- 上 Ruler のコンテキストメニューから「ここに垂直ガイドを追加」、左 Ruler から「ここに水平ガイドを追加」を選ぶと、右クリックした目盛りの world 座標へ Guide を作成します。
- 配置済み Guide と Ruler の接点には、垂直 Guide で下向き、水平 Guide で右向きの小さな三角マーカーを表示します。
- Guide はドラッグで同じ方向の world 座標へ移動できます。
- Guide または三角マーカーのコンテキストメニューから「位置を変更…」を選ぶと、現在位置を初期値にした数値入力で垂直 Guide の X または水平 Guide の Y world 座標を直接変更できます。空文字、数値以外、非有限値は確定できません。
- Guide を対応する Ruler 側へ戻すか、コンテキストメニューの「ガイドを削除」で削除できます。
- 三角マーカーは Guide 本体と同じドラッグ移動、Ruler 戻し削除、右クリックコンテキストメニューを提供します。
- Settings の「ガイドを表示」が無効な間は Guide を描画せず、Ruler から新規作成もしません。保存済み Guide 位置は保持します。
- Ruler、Guide、Grid の表示切替は独立しています。

ガイドを一度追加、移動、数値変更、削除するごとに一件の履歴を記録します。ドラッグの途中や表示の切り替えだけでは原稿や履歴は変化しません。

`og-core` と `og-storage` が HTML、注釈と共通の手順で変更前後の原稿を照合します。`.ogp` が外部で変わった場合、古い履歴をそのまま適用しません。

## Verification

- 座標変換は viewport → world → viewport の往復で一致すること。
- Zoom ごとの目盛り間隔が過密にならないこと。
- Sidebar / Inspector / window chrome / Ruler の回避矩形が一致すること。
- Guide の追加・更新・削除が選択中 Chapter / Collection の `.ogp` `guides[]` だけへ反映されること。
- Ruler のコンテキストメニューから右クリックした目盛り位置へ Guide を追加できること。
- Guide のコンテキストメニューから現在位置を直接入力でき、不正値を確定できないこと。
- Guide の追加・移動・削除を1操作ずつ Undo / Redo でき、HTML・注釈と同じ確定順で統合履歴が進むこと。
- 履歴対象の `guides[]` が外部変更されていた場合は、古い履歴を適用せず最新値を保持すること。
- Guide を保存しても HTML と CSS が更新されないこと。
- app または別環境で同じ `.ogp` を開いて Guide が復元されること。
