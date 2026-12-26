import test from "node:test";
import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { runInNewContext } from "node:vm";

const source = readFileSync(new URL("../../Client/values.js", import.meta.url), "utf8");
const { scrub, parts, layout } = runInNewContext(source + "\nOGValues");

test("数値のドラッグで単位、下限、粒度を保つ", () => {
  // コンディション：値なし、単位付き、負値、修飾キーなどの組を用意する（Given）
  const cases = [
    ["width", "", 2, {}, ""], ["width", "", -8, {}, ""], ["width", "", 3, {}, "1px"],
    ["width", "0", 6, {}, "2px"], ["height", "10%", -60, {}, "0%"], ["scale", "1", 6, {}, "1.1"],
    ["height", "3rem", 6, { altKey: true }, "3.2rem"], ["padding", "4px", 3, { shiftKey: true }, "14px"],
    ["font-weight", "450", 9, {}, "480"], ["font-weight", "999", 6, {}, "1000"],
    ["line-height", "1.2", -3, {}, "1.15"], ["margin", "1px", -9, {}, "-2px"],
    ["letter-spacing", "-.2em", 3, { altKey: true }, "-0.1em"],
    ["stroke-width", "1", 6, { altKey: true }, "1.05"], ["stroke-width", "2", -99, {}, "0"],
    ["opacity", "0.99", 12, {}, "1"], ["opacity", "50%", 6, {}, "52%"],
    ["animation-delay", "100ms", -15, {}, "-150ms"], ["animation-duration", "0.2s", -99, {}, "0s"],
    ["z-index", "1", -9, { altKey: true }, "-2"], ["width", "calc(100% - 8px)", 3, {}, undefined],
    ["color", "red", 3, {}, undefined], ["width", "var(--x)", 4, {}, undefined]
  ];
  // 検証内容：ポインタ移動をプロパティごとに値へ変換する（When）
  for (const [key, initial, delta, modifier, expected] of cases) {
    const actual = scrub(key, initial, delta, modifier);
    // 期待値：未操作や非対応の式を含め、指定した値の表現を失わない（Then）
    assert.equal(actual, expected, key + ": " + initial);
  }
});

test("項目別の編集では変更時だけ再構成する", () => {
  // コンディション：項目、既存値、変更位置と期待する CSS を揃える（Given）
  const cases = [
    ["padding", "2px  4px", 1, "6px", "2px 6px 2px 4px"],
    ["margin", "0 auto 4px", 0, "4px", "4px auto"],
    ["border-radius", "10px", 2, "4px", "10px 10px 4px"],
    ["gap", "4px", 1, "8px", "4px 8px"],
    ["scale", "100% 80%", 0, "80%", "80%"],
    ["transform-origin", "25% 30% 8px", 2, "1rem", "25% 30% 1rem"],
    ["border", "2px solid rgb(10 20 30)", 1, "dotted", "2px dotted rgb(10 20 30)"],
    ["box-shadow", "inset 0 2px 4px rgba(0,0,0,0.1)", 2, "5px", "inset 0 2px 5px rgba(0,0,0,0.1)"],
    ["background", "linear-gradient(45deg, #111, #123 70%, #fff)", 1, "tomato", "linear-gradient(45deg, tomato, #123 70%, #fff)"],
    ["flex", "1 0 50%", 1, "1", "1 1 50%"], ["height", "40px", 1, "rem", "40rem"],
    ["width", "min(100%, 480px)", 1, "60rem", "min(100%, 60rem)"],
    ["width", "clamp(14px, 2vw, 32px)", 1, "4vw", "clamp(14px, 4vw, 32px)"],
    ["animation-timeline", "view(y 4px)", 1, "10%", "view(y 10% 4px)"],
    ["animation-timeline", "scroll()", 0, "root", "scroll(root block)"]
  ];
  // 検証内容：無変更時と、単一の欄だけを変更した結果を比較する（When）
  for (const [name, raw, index, value, expected] of cases) {
    const model = parts(name, raw);
    const unchanged = model.fields.map(([, , initial]) => initial);
    const modified = { ...unchanged, [index]: value };
    // 期待値：変更を確定するまでは正本へ書き戻す値を返さない（Then）
    assert.equal(model.serialize(unchanged), undefined, raw);
    assert.equal(model.serialize(modified), expected, raw);
  }
});

test("安全に分解できない式には原文入力だけを使う", () => {
  // コンディション：複数値、関数、コメントを含む指定を用意する（Given）
  const cases = [
    ["padding", "2em /* 識別 */ 4px"], ["margin", "var(--indent, 2px)"], ["border-radius", "4px / 2px"],
    ["scale", "none"], ["scale", "1 2 3"], ["scale", "calc(2 - 1)"],
    ["width", "min(100%, calc(20px + 10%))"], ["width", "min(12px) 20px"],
    ["box-shadow", "1px 0 red, 2px 0 blue"], ["background", "linear-gradient(to top, red, blue)"],
    ["background", "linear-gradient(45deg, red 10% 40%, blue)"], ["flex", "auto"],
    ["animation-timeline", "view(x), scroll(y)"], ["animation-timeline", "--scroll"]
  ];
  // 検証内容：編集補助手段が適用できるかを判定する（When）
  for (const [property, source] of cases) {
    const model = parts(property, source);
    // 期待値：推測で値を分割しない（Then）
    assert.equal(model, undefined, source);
  }
});


test("整列軸は Flex の方向、書字方向と Grid で分ける", () => {
  // コンディション：縦書き・横書きと配置の各組み合わせを用意する（Given）
  const rows = [
    ["flex", "row-reverse", "horizontal-tb", "flex", "横"],
    ["inline-flex", "column", "horizontal-tb", "flex", "縦"],
    ["inline flex", "column-reverse", "vertical-rl", "flex", "横"],
    ["inline-grid", "column", "vertical-lr", "grid", "縦"],
    ["grid", "column", "horizontal-tb", "grid", "横"],
    ["block", "", "horizontal-tb", "flow", "横"]
  ];
  for (const [display, axis, mode, kind, expected] of rows) {
    // 検証内容：レンダラーの返す値から有効な軸を求める（When）
    const axes = layout({ display, "flex-direction": axis, "writing-mode": mode, position: "relative" });
    // 期待値：Flex 方向は Grid に影響せず、行と列は書字方向に追従する（Then）
    assert.equal(axes.mode, kind);
    assert.equal(axes.positioned, true);
    assert.equal(axes.justify, expected);
    assert.notEqual(axes.align, expected);
  }
  assert.equal(layout({position:"static"}).positioned, false);
});
