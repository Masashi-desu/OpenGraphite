# Canvas Object References

## Purpose

Canvas Object Reference は、project 内の page / component HTML にある任意階層の OpenGraphite node を、別の Chapter / Collection キャンバス直下へ編集可能な参照として配置する機能である。参照表示は新しい HTML subtree や component instance を作らず、元 node の正本 HTML / companion CSS を表示・編集する別 viewport として扱う。

## Source of Truth

配置情報は `.ogp` の選択中 container に保存する。

- Pages canvas: `chapters[].references[]`
- Components canvas: `collections[].references[]`

```json
{
  "references": [
    {
      "internalID": "4s7m2p9xk1",
      "referenceID": "ogref:component-node:collection-internal-id:component-internal-id:node-internal-id",
      "x": 640,
      "y": 320,
      "width": 360,
      "height": 240
    }
  ]
}
```

各 field の契約は次のとおりである。

- `internalID`: `.ogp` 内で配置自体を一意に識別する不透明 ID。
- `referenceID`: `ogref:node:<chapterInternalID>:<pageInternalID>:<nodeInternalID>` または `ogref:component-node:<collectionInternalID>:<componentInternalID>:<nodeInternalID>`。
- `x` / `y`: container canvas の canonical world 座標。右クリック位置を配置原点として保存する。
- `width` / `height` は参照元を等倍以下で収める上限。ID の貼り付けでは 320 × 180 を初期値にする。レイヤーから配置した場合は実測値を使い、上限の初期値を幅 80、高さ 48 以上とする。

`references` は省略可能。座標は −1,000,000 から 1,000,000、幅と高さは 1 から 1,000,000 の有限値を受け付ける。画面確認だけで保存値は変わらない。

## Resolution and Editing

参照 ID は container、page / component、`data-og-internal-id` の順に厳密一致で解決する。DOM の深さ、tag name、親 node の種類には依存せず、page root を除く任意階層の `[data-og-internal-id]` node を対象にできる。`ogref:page`、`ogref:component`、Chapter、Collection、annotation の参照 ID は受け付けない。page 全体は既存の page / component card 配置を使う。

配置先 segment と参照元 segment は独立している。Pages canvas から component node を参照することも、Components canvas から page node を参照することもできる。配置を選択して Canvas / Layers / Inspector から node を編集した場合、保存先は常に参照元 HTML と同名 companion CSS であり、同じ参照元を表示するすべての viewport に同期される。

`references[]` に保存するのは参照 ID と配置の範囲。参照先の DOM や CSS を複製しない。追加前に `Project::reference_target` でプロジェクト内の配置と要素を解決する。

## Visual Fidelity Contract

選択中のエンジンで元のページを描画し、対象の border box に合わせて表示する。

1. 参照元ページの viewport、スタイル、親のレイアウトを適用した対象要素の `getBoundingClientRect()` を使う。サブツリーを別の HTML に作り直さない。
2. CSS `margin` は border box の外側にあるため参照本体へ含めない。`padding`、`border`、`background`、子 content など border box 内の見た目は参照元どおり保持する。
3. 対象 node が `width x height` の最大表示領域を超える場合は、`min(1, maxWidth / sourceWidth, maxHeight / sourceHeight)` の共通倍率を両軸へ適用する。拡大、縦横別倍率による歪み、対象の一部を落とす crop は行わない。
4. 参照カード本体、背景、境界線、選択枠、ヒット領域の寸法は `sourceBorderBox x scale` と一致させる。最大表示領域の未使用部分を背景で埋めず、letterbox状の空白を対象 node の見た目へ混入させない。
5. 左上情報カードの寸法表示は `.ogp` の最大表示領域ではなく、現在Canvas上に描画している縮小後実寸を示す。参照元のHTML / CSS編集、locale、component展開などでnode実寸が変わった場合は再計測して本体と寸法表示を追従させる。
6. 読み込み中は最大表示領域内に進捗表示を出してよいが、node解決後の正常表示へ読み込み用背景を残さない。解決不能時は実物表示ではなくエラー状態であることを明示する。
7. 文書のスクロールを相殺して対象の左上を配置位置に合わせる。切り抜き後の寸法を表示枠、タイトル、選択枠とヒットテストに使用する。

## Placement Boundary

参照配置は Chapter / Collection キャンバス直下の sibling であり、page card、component card、任意の HTML object、annotation の内部には入らない。右クリック開始点として有効なのは、HTML card や参照 object ではないキャンバス背景だけである。

この境界により、参照配置操作は source HTML の DOM、親子関係、layout、`data-og-*`、companion CSS を変更しない。HTML 内で再利用可能な実装構造が必要な場合は、従来どおり component master と `<og-instance>` を使う。

## App Interaction

1. レイヤーのメニューから「キャンバスに参照を配置」を選ぶ。安定した参照がない場合は明示的に ID を付ける。
2. 別のグループへ配置するときは参照 ID をコピーし、配置先でキャンバスの空き領域を右クリックして「参照 ID から配置」に貼り付ける。挿入位置には右クリックした場所をキャンバスの座標に変換して用いる。
3. 追加後は参照カード上で対象を選んで原稿を編集できる。配置だけを動かす場合はタイトルをドラッグする。配置の Inspector から寸法の変更、元のファイルを開く操作、参照 ID のコピー、配置の削除を行える。


## Undo and Redo

参照配置の追加、移動、削除は、それぞれ一回の `.ogp` 保存を一つの操作として editor 全体の統合 Undo / Redo 時系列へ記録する。`⌘Z` とやり直しは Chapter / Collection の `references[]` だけを変更前後の配列へ戻し、参照元 HTML / companion CSS や、同じ manifest にある無関係な metadata を巻き戻さない。

履歴を適用する前にファイル内容を照合する。外部で変更された `.ogp` へ古い配置を上書きしない。

参照 viewport から行った node 編集は通常 card からの編集と同じ文書履歴へ記録する。HTML と同名 companion CSS の両方を一操作の前後状態として扱い、CSS-only 編集もファイル未作成状態を含めて `⌘Z` / やり直しで復元する。履歴は表示 viewport の clone を保持せず、常に参照元ファイルへ適用して同じ正本を表示するすべての viewport を再同期する。HTML または companion CSS が外部変更されて履歴の期待値と一致しない場合も、外部値を上書きせず履歴適用を中止する。

## Agent, Build, and Screenshot Boundary

`ogkiln project inspect` と MCP project summary は、各 Chapter / Collection の配置数を `referenceCount` として返す。現時点で参照配置専用の CLI / MCP write operation は提供せず、App が `references[]` を編集する。

`ogkiln build` は `.ogp`、参照ノードの複製や配置を公開物に含めない。`screenshot canvas` は表示カードに加えて参照を描画し、その前面に注釈を合成する。`screenshot page` と `screenshot node` は配置先の情報を含めない。単体の切り抜きではページ上の左右・上下端を外向きに丸める。参照カードは独自の原点に置くため、単体の切り抜きと 1 ピクセル差が出る場合がある。
