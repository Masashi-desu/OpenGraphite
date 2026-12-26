import AppKit
import Foundation
import SwiftUI

/// 論理名（日本語）: インスペクタービュー
/// 概要: 選択ノードの `data-og-*` と編集対象 CSS declaration を表示・編集する右ペインです。
struct InspectorView: View {
    @EnvironmentObject private var store: EditorStore

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            HStack {
                Text("Inspector")
                    .font(.headline)
                Spacer()
            }
            .padding(.top, EditorOverlayMetrics.titlebarInset)
            .padding(.horizontal, EditorColumnStyle.outerPadding + 4)
            .padding(.bottom, 14)

            if let projectResource = store.selectedProjectResource {
                ProjectResourceInspectorView(
                    resource: projectResource,
                    loadedProject: store.loadedProject,
                    designTokens: store.projectDesignTokens,
                    i18nInspection: store.projectI18nRuntimeInspection,
                    migrationStatus: store.projectMigrationStatus,
                    onUpdateDesignToken: store.updateProjectDesignToken,
                    onRemoveDesignToken: store.removeProjectDesignToken,
                    onRecommendI18n: store.recommendI18nForProject,
                    onUpdateI18nRuntime: store.updateProjectI18nRuntime,
                    onPreviewMigration: store.previewProjectMigration
                )
            } else if let node = store.selectedNode {
                let objectFitTarget = node.renderTarget(for: "object-fit")
                let strokeWidthTarget = node.renderTarget(for: "stroke-width")
                let maskImageTarget = node.renderTarget(for: "mask-image")
                let webkitMaskImageTarget = node.renderTarget(for: "-webkit-mask-image")
                let hasIconProvenance = node.iconLibrary != nil || node.iconName != nil || node.iconSource != nil
                let hasIconEditingCapability = node.supports(.editIcon)
                ScrollView {
                    VStack(alignment: .leading, spacing: 14) {
                        NodeSummaryPanel(node: node)
                        NodeInspectionStatusPanel(
                            node: node,
                            onAdoptNode: { store.previewSelectedNodeAdoption(scope: .node) },
                            onAdoptSubtree: { store.previewSelectedNodeAdoption(scope: .subtree) }
                        )

                        Group {
                            if let componentSource = store.selectedComponentSource {
                                ComponentSourceSection(source: componentSource) {
                                    store.revealComponentSource(componentSource)
                                }
                            }

                            InspectorSection(title: "Context", sectionID: .context) {
                                InspectorInfoRow(label: "tag", value: node.tagName)
                                if let standardID = node.standardID {
                                    InspectorInfoRow(label: "id", value: standardID)
                                }
                                if let authoredID = node.authoredID {
                                    InspectorInfoRow(label: "data-og-id", value: authoredID)
                                }
                                if let legacyTypeHint = node.legacyTypeHint {
                                    InspectorInfoRow(label: "legacy data-og-type", value: legacyTypeHint)
                                }
                                InspectorInfoRow(
                                    label: "capabilities",
                                    value: node.capabilities.map(\.rawValue).sorted().joined(separator: ", ")
                                )
                                InspectorInfoRow(
                                    label: "computed display",
                                    value: node.computedStyle.display.isEmpty ? "-" : node.computedStyle.display
                                )
                                InspectorInfoRow(
                                    label: "computed position",
                                    value: node.computedStyle.position.isEmpty ? "-" : node.computedStyle.position
                                )
                                InspectorInfoRow(
                                    label: "computed visibility",
                                    value: node.computedStyle.visibility.isEmpty ? "-" : node.computedStyle.visibility
                                )
                                InspectorInfoRow(
                                    label: "computed content-visibility",
                                    value: node.computedStyle.contentVisibility.isEmpty
                                        ? "-"
                                        : node.computedStyle.contentVisibility
                                )
                                InspectorInfoRow(label: "rendered", value: node.isHidden ? "hidden" : "visible")
                                InspectorInfoRow(
                                    label: "hidden attribute",
                                    value: node.hasHiddenAttribute ? "present" : "absent"
                                )
                                if node.hasIncompleteCSSProvenance {
                                    Text("一部stylesheetは読み取り不能です。computed値は表示できますが、そのsource ruleはread-onlyです。")
                                        .font(.caption2)
                                        .foregroundStyle(.secondary)
                                        .fixedSize(horizontal: false, vertical: true)
                                }
                                EditableAttributeField(
                                    label: "role",
                                    value: node.role ?? "",
                                    isPresent: node.hasAuthoredAttribute(named: "role"),
                                    onCommit: { value in
                                        store.updateNodeAttribute(name: "role", value: value)
                                    },
                                    onRemove: { store.removeNodeAttribute(name: "role") }
                                )
                                .id("\(node.id)-role")

                                if node.supportsEditingAttribute("href") {
                                    EditableAttributeField(
                                        label: "href",
                                        value: node.attributes["href"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "href"),
                                        onCommit: { value in store.updateNodeAttribute(name: "href", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "href") }
                                    )
                                    .id("\(node.id)-href")

                                    EditableAttributeField(
                                        label: "target",
                                        value: node.attributes["target"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "target"),
                                        onCommit: { value in store.updateNodeAttribute(name: "target", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "target") }
                                    )
                                    .id("\(node.id)-target")
                                }

                                if node.supportsEditingAttribute("aria-label") {
                                    EditableAttributeField(
                                        label: "aria-label",
                                        value: node.attributes["aria-label"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "aria-label"),
                                        onCommit: { value in store.updateNodeAttribute(name: "aria-label", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "aria-label") }
                                    )
                                    .id("\(node.id)-aria-label")
                                }

                                if node.supportsEditingAttribute("value") {
                                    EditableAttributeField(
                                        label: "value",
                                        value: node.attributes["value"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "value"),
                                        onCommit: { value in store.updateNodeAttribute(name: "value", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "value") }
                                    )
                                    .id("\(node.id)-value")
                                }
                            }

                        if node.supports(.editLayout) {
                            InspectorSection(title: "Alignment", sectionID: .alignment) {
                                NodeAlignmentControls(node: node) { values in
                                    store.updateSelectedNodeCSSVariables(values: values)
                                }
                            }
                            .disabled(node.hasIncompleteCSSProvenance)

                            InspectorSection(title: "Layout", sectionID: .layout) {
                            InspectorLayoutModeTiles(value: node.layout ?? "") { value in
                                store.updateSelectedNodeLayout(mode: value)
                            }

                            CSSVariableField(key: "display", value: node.cssVariables["display"] ?? "") { value in
                                store.updateCSSVariable(key: "display", value: value)
                            }
                            .id("\(node.id)-display")

                            CSSEnumVariableField(
                                key: "flex-direction",
                                value: node.cssVariables["flex-direction"] ?? "",
                                options: ["row", "row-reverse", "column", "column-reverse"]
                            ) { value in
                                store.updateCSSVariable(key: "flex-direction", value: value)
                            }
                            .id("\(node.id)-flex-direction")

                            CSSVariableField(
                                key: "grid-template-columns",
                                value: node.cssVariables["grid-template-columns"] ?? ""
                            ) { value in
                                store.updateCSSVariable(key: "grid-template-columns", value: value)
                            }
                            .id("\(node.id)-grid-template-columns")

                            CSSVariableField(
                                key: "grid-template-rows",
                                value: node.cssVariables["grid-template-rows"] ?? ""
                            ) { value in
                                store.updateCSSVariable(key: "grid-template-rows", value: value)
                            }
                            .id("\(node.id)-grid-template-rows")

                            CSSEnumVariableField(
                                key: "grid-auto-flow",
                                value: node.cssVariables["grid-auto-flow"] ?? "",
                                options: ["row", "column", "dense", "row dense", "column dense"]
                            ) { value in
                                store.updateCSSVariable(key: "grid-auto-flow", value: value)
                            }
                            .id("\(node.id)-grid-auto-flow")

                            CSSEnumVariableField(
                                key: "visibility",
                                value: node.cssVariables["visibility"] ?? "",
                                options: ["visible", "hidden", "collapse"]
                            ) { value in
                                store.updateCSSVariable(key: "visibility", value: value)
                            }
                            .id("\(node.id)-visibility")

                            CSSPairVariableField(
                                key: "gap",
                                value: node.cssVariables["gap"] ?? "",
                                firstLabel: "Row",
                                secondLabel: "Column"
                            ) { value in
                                store.updateCSSVariable(key: "gap", value: value)
                            }
                            .id("\(node.id)-gap")

                            CSSBoxVariableField(
                                key: "padding",
                                value: node.cssVariables["padding"] ?? "",
                                labels: ["T", "R", "B", "L"]
                            ) { value in
                                store.updateCSSVariable(key: "padding", value: value)
                            }
                            .id("\(node.id)-padding")

                            CSSBoxVariableField(
                                key: "margin",
                                value: node.cssVariables["margin"] ?? "",
                                labels: ["T", "R", "B", "L"]
                            ) { value in
                                store.updateCSSVariable(key: "margin", value: value)
                            }
                            .id("\(node.id)-margin")

                            CSSFlexVariableField(key: "flex", value: node.cssVariables["flex"] ?? "") { value in
                                store.updateCSSVariable(key: "flex", value: value)
                            }
                            .id("\(node.id)-flex")
                            }
                            .disabled(node.hasIncompleteCSSProvenance)

                            InspectorSection(title: "Position", sectionID: .position) {
                            CSSSegmentedEnumVariableField(
                                key: "position",
                                value: node.cssVariables["position"] ?? "",
                                options: ["static", "relative", "absolute", "fixed", "sticky"]
                            ) { value in
                                store.updateCSSVariable(key: "position", value: value)
                            }
                            .id("\(node.id)-position")

                            CSSInsetVariableGroup(
                                idPrefix: node.id,
                                top: node.cssVariables["top"] ?? "",
                                right: node.cssVariables["right"] ?? "",
                                bottom: node.cssVariables["bottom"] ?? "",
                                left: node.cssVariables["left"] ?? ""
                            ) { key, value in
                                store.updateCSSVariable(key: key, value: value)
                            }

                            CSSVariableField(key: "z-index", value: node.cssVariables["z-index"] ?? "") { value in
                                store.updateCSSVariable(key: "z-index", value: value)
                            }
                            .id("\(node.id)-z-index")
                            }
                            .disabled(node.hasIncompleteCSSProvenance)

                            InspectorSection(title: "Dimensions", sectionID: .dimensions) {
                            CSSDimensionVariableField(key: "width", value: node.cssVariables["width"] ?? "") { value in
                                store.updateCSSVariable(key: "width", value: value)
                            }
                            .id("\(node.id)-width")

                            CSSDimensionVariableField(key: "height", value: node.cssVariables["height"] ?? "") { value in
                                store.updateCSSVariable(key: "height", value: value)
                            }
                            .id("\(node.id)-height")

                            CSSDimensionVariableField(key: "min-width", value: node.cssVariables["min-width"] ?? "") { value in
                                store.updateCSSVariable(key: "min-width", value: value)
                            }
                            .id("\(node.id)-min-width")

                            CSSDimensionVariableField(key: "min-height", value: node.cssVariables["min-height"] ?? "") { value in
                                store.updateCSSVariable(key: "min-height", value: value)
                            }
                            .id("\(node.id)-min-height")

                            CSSDimensionVariableField(key: "max-width", value: node.cssVariables["max-width"] ?? "") { value in
                                store.updateCSSVariable(key: "max-width", value: value)
                            }
                            .id("\(node.id)-max-width")
                            }
                            .disabled(node.hasIncompleteCSSProvenance)
                        }

                        InspectorSection(title: "Appearance", sectionID: .appearance) {
                            CSSBoxVariableField(
                                key: "border-radius",
                                value: node.cssVariables["border-radius"] ?? "",
                                labels: ["TL", "TR", "BR", "BL"]
                            ) { value in
                                store.updateCSSVariable(key: "border-radius", value: value)
                            }
                            .id("\(node.id)-radius")

                            CSSBorderVariableField(key: "border", value: node.cssVariables["border"] ?? "") { value in
                                store.updateCSSVariable(key: "border", value: value)
                            }
                            .id("\(node.id)-border")

                            CSSBackgroundVariableField(
                                key: "background",
                                value: node.cssVariables["background"] ?? ""
                            ) { value in
                                store.updateCSSVariable(key: "background", value: value)
                            }
                            .id("\(node.id)-background")

                            if !hasIconEditingCapability {
                                CSSColorVariableField(
                                    key: "color",
                                    value: node.cssVariables["color"] ?? "",
                                    initialColor: .black
                                ) { value in
                                    store.updateCSSVariable(key: "color", value: value)
                                }
                                .id("\(node.id)-foreground")
                            }
                        }
                        .disabled(node.hasIncompleteCSSProvenance)

                        if node.supports(.editText) {
                            TextContentSection(node: node)

                            InspectorSection(title: "Typography", sectionID: .typography) {
                                InspectorTypographyPreview(
                                    sampleText: fontPreviewText(for: node),
                                    cssFontFamily: node.cssVariables["font-family"] ?? node.resolvedFontFamily ?? "",
                                    fontSize: node.cssVariables["font-size"] ?? "",
                                    fontWeight: node.cssVariables["font-weight"] ?? "",
                                    lineHeight: node.cssVariables["line-height"] ?? "",
                                    letterSpacing: node.cssVariables["letter-spacing"] ?? "",
                                    textAlign: node.cssVariables["text-align"] ?? ""
                                )
                                .id("\(node.id)-typography-preview")

                                CSSFontFamilyVariableField(
                                    key: "font-family",
                                    value: node.cssVariables["font-family"] ?? "",
                                    resolvedValue: node.resolvedFontFamily ?? "",
                                    sampleText: fontPreviewText(for: node)
                                ) { value in
                                    store.updateCSSVariable(key: "font-family", value: value)
                                } onSelectCandidate: { candidate in
                                    Task { await store.applyFontCandidate(candidate) }
                                }
                                .id("\(node.id)-font-family")

                                InspectorFieldGrid {
                                    CSSNumericUnitVariableField(key: "font-size", value: node.cssVariables["font-size"] ?? "", units: ["px", "rem", "em", "%"]) { value in
                                        store.updateCSSVariable(key: "font-size", value: value)
                                    }
                                    .id("\(node.id)-font-size")

                                    CSSNumericUnitVariableField(key: "font-weight", value: node.cssVariables["font-weight"] ?? "", units: [""]) { value in
                                        store.updateCSSVariable(key: "font-weight", value: value)
                                    }
                                    .id("\(node.id)-font-weight")

                                    CSSNumericUnitVariableField(key: "line-height", value: node.cssVariables["line-height"] ?? "", units: ["", "px", "%", "em"]) { value in
                                        store.updateCSSVariable(key: "line-height", value: value)
                                    }
                                    .id("\(node.id)-line-height")

                                    CSSNumericUnitVariableField(key: "letter-spacing", value: node.cssVariables["letter-spacing"] ?? "", units: ["px", "em", "rem", ""]) { value in
                                        store.updateCSSVariable(key: "letter-spacing", value: value)
                                    }
                                    .id("\(node.id)-letter-spacing")
                                }

                                CSSGlyphEnumVariableField(
                                    key: "text-align",
                                    value: node.cssVariables["text-align"] ?? "",
                                    options: InspectorOptionCatalog.textAlign
                                ) { value in
                                    store.updateCSSVariable(key: "text-align", value: value)
                                }
                                .id("\(node.id)-text-align")

                                CSSEnumVariableField(
                                    key: "overflow-wrap",
                                    value: node.cssVariables["overflow-wrap"] ?? "",
                                    options: ["normal", "break-word", "anywhere"]
                                ) { value in
                                    store.updateCSSVariable(key: "overflow-wrap", value: value)
                                }
                                .id("\(node.id)-overflow-wrap")
                            }
                            .disabled(node.hasIncompleteCSSProvenance)
                        }

                        if node.supports(.editMedia) {
                            InspectorSection(title: "Media", sectionID: .media) {
                                if let objectFitTarget {
                                    RenderTargetProvenanceView(target: objectFitTarget)
                                    Group {
                                        if RenderTargetInspectorControlStyle.supportsObjectFitGlyph(
                                            objectFitTarget.displayValue
                                        ) {
                                            CSSGlyphEnumVariableField(
                                                key: "object-fit",
                                                value: objectFitTarget.displayValue,
                                                options: InspectorOptionCatalog.objectFit
                                            ) { value in
                                                store.updateRelatedStyleDeclaration(property: "object-fit", value: value)
                                            }
                                        } else {
                                            CSSVariableField(key: "object-fit", value: objectFitTarget.displayValue) { value in
                                                store.updateRelatedStyleDeclaration(property: "object-fit", value: value)
                                            }
                                        }
                                    }
                                    .id("\(node.id)-object-fit")
                                    .disabled(node.hasIncompleteCSSProvenance)
                                }

                                if node.supportsEditingAttribute("src") {
                                    EditableAttributeField(
                                        label: "src",
                                        value: node.attributes["src"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "src"),
                                        onCommit: { value in store.updateNodeAttribute(name: "src", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "src") }
                                    )
                                    .id("\(node.id)-src")
                                }

                                if node.supportsEditingAttribute("alt") {
                                    EditableAttributeField(
                                        label: "alt",
                                        value: node.attributes["alt"] ?? "",
                                        isPresent: node.hasAuthoredAttribute(named: "alt"),
                                        onCommit: { value in store.updateNodeAttribute(name: "alt", value: value) },
                                        onRemove: { store.removeNodeAttribute(name: "alt") }
                                    )
                                    .id("\(node.id)-alt")
                                }
                            }
                        }

                        if hasIconEditingCapability {
                            InspectorSection(title: "Icon", sectionID: .icon) {
                                if hasIconProvenance {
                                    IconAttributeOptionPicker(
                                        label: "data-og-icon-library",
                                        value: node.iconLibrary ?? "lucide",
                                        options: ["lucide"]
                                    ) { value in
                                        store.updateIcon(
                                            library: value,
                                            name: node.iconName ?? "circle",
                                            source: node.iconSource ?? "inline"
                                        )
                                    }
                                    .id("\(node.id)-icon-library")

                                    IconAttributeOptionPicker(
                                        label: "data-og-icon-source",
                                        value: node.iconSource ?? "inline",
                                        options: ["inline", "cdn", "library"]
                                    ) { value in
                                        store.updateIcon(
                                            library: node.iconLibrary ?? "lucide",
                                            name: node.iconName ?? "circle",
                                            source: value
                                        )
                                    }
                                    .id("\(node.id)-icon-source")

                                    EditableAttributeField(
                                        label: "data-og-icon-name",
                                        value: node.iconName ?? ""
                                    ) { value in
                                        store.updateIcon(
                                            library: node.iconLibrary ?? "lucide",
                                            name: value,
                                            source: node.iconSource ?? "inline"
                                        )
                                    }
                                    .id("\(node.id)-icon-name")
                                }

                                CSSColorVariableField(
                                    key: "color",
                                    value: node.cssVariables["color"] ?? "",
                                    initialColor: .white
                                ) { value in
                                    store.updateCSSVariable(key: "color", value: value)
                                }
                                .id("\(node.id)-icon-foreground")
                                .disabled(node.hasIncompleteCSSProvenance)

                                if let strokeWidthTarget {
                                    RenderTargetProvenanceView(target: strokeWidthTarget)
                                    Group {
                                        if RenderTargetInspectorControlStyle.supportsStrokeWidthNumeric(
                                            strokeWidthTarget.displayValue
                                        ) {
                                            CSSNumericUnitVariableField(
                                                key: "stroke-width",
                                                value: strokeWidthTarget.displayValue,
                                                units: ["", "px"]
                                            ) { value in
                                                store.updateRelatedStyleDeclaration(property: "stroke-width", value: value)
                                            }
                                        } else {
                                            CSSVariableField(key: "stroke-width", value: strokeWidthTarget.displayValue) { value in
                                                store.updateRelatedStyleDeclaration(property: "stroke-width", value: value)
                                            }
                                        }
                                    }
                                    .id("\(node.id)-stroke-width")
                                    .disabled(node.hasIncompleteCSSProvenance)
                                }

                                if let maskImageTarget {
                                    RenderTargetProvenanceView(target: maskImageTarget)
                                    CSSVariableField(key: "mask-image", value: maskImageTarget.displayValue) { value in
                                        store.updateRelatedStyleDeclaration(property: "mask-image", value: value)
                                    }
                                    .id("\(node.id)-mask-image")
                                    .disabled(node.hasIncompleteCSSProvenance)
                                }

                                if let webkitMaskImageTarget {
                                    RenderTargetProvenanceView(target: webkitMaskImageTarget)
                                    CSSVariableField(
                                        key: "-webkit-mask-image",
                                        value: webkitMaskImageTarget.displayValue
                                    ) { value in
                                        store.updateRelatedStyleDeclaration(property: "-webkit-mask-image", value: value)
                                    }
                                    .id("\(node.id)-webkit-mask-image")
                                    .disabled(node.hasIncompleteCSSProvenance)
                                }
                            }
                        }

                        InspectorSection(title: "Effects", sectionID: .effects) {
                            CSSShadowVariableField(key: "box-shadow", value: node.cssVariables["box-shadow"] ?? "") { value in
                                store.updateCSSVariable(key: "box-shadow", value: value)
                            }
                            .id("\(node.id)-shadow")

                            CSSPairVariableField(
                                key: "transform-origin",
                                value: node.cssVariables["transform-origin"] ?? "",
                                firstLabel: "X",
                                secondLabel: "Y"
                            ) { value in
                                store.updateCSSVariable(key: "transform-origin", value: value)
                            }
                            .id("\(node.id)-transform-origin")

                            CSSScaleVariableField(value: node.cssVariables["scale"] ?? "") { value in
                                store.updateCSSVariable(key: "scale", value: value)
                            }
                            .id("\(node.id)-scale")
                        }
                        .disabled(node.hasIncompleteCSSProvenance)

                        AnimationInspectorSection(node: node) { key, value in
                            store.updateCSSVariable(key: key, value: value)
                        }
                        .disabled(node.hasIncompleteCSSProvenance)

                        ScrollTimelineInspectorSection(
                            node: node,
                            appliedParentContext: store.selectedAppliedParentAnimationContext
                        ) { key, value in
                            store.updateCSSVariable(key: key, value: value)
                        }
                        .disabled(node.hasIncompleteCSSProvenance)
                        }
                        .disabled(!node.hasStableReference)
                    }
                    .padding(.horizontal, 12)
                    .padding(.vertical, 12)
                    .frame(maxWidth: .infinity, alignment: .topLeading)
                }
                .frame(maxWidth: .infinity)
            } else if let page = store.selectedPage {
                PageInspectorView(
                    page: page,
                    htmlDocumentContext: store.selectedHTMLDocumentContext,
                    i18nInspection: store.selectedI18nRuntimeInspection,
                    localeTypography: store.selectedLocaleTypography,
                    onOpenI18nRuntime: {
                        store.selectProjectResource(.i18nRuntime)
                    },
                    onUpdateLocaleTypography: { locale, value in
                        store.updateSelectedLocaleTypography(locale: locale, fontFamily: value)
                    },
                    onSelectLocaleFontCandidate: { locale, candidate in
                        Task { await store.applySelectedLocaleFontCandidate(locale: locale, candidate: candidate) }
                    }
                ) { x, y, width, height, name, previewContext, htmlDocumentContext in
                    store.updateSelectedHTMLDocumentContext(htmlDocumentContext)
                    store.updateSelectedPageCanvas(
                        x: x,
                        y: y,
                        width: width,
                        height: height,
                        name: name,
                        previewContext: previewContext
                    )
                }
                .id(page.id)
            } else if store.selectedCanvasSegment == .pages, let chapter = store.selectedChapter {
                ChapterInspectorView(
                    chapter: chapter,
                    referenceID: store.chapterReferenceID(for: chapter)
                )
                .id(chapter.internalID)
            } else {
                InspectorEmptyStateView()
                .frame(maxWidth: .infinity, maxHeight: .infinity)
            }
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topLeading)
        .sheet(item: $store.nodeAdoptionPreview) { preview in
            NodeAdoptionPreviewSheet(
                preview: preview,
                onApply: store.applyNodeAdoptionPreview,
                onCancel: store.cancelNodeAdoptionPreview
            )
        }
        .sheet(item: $store.projectMigrationPreview) { preview in
            ProjectMigrationPreviewSheet(
                preview: preview,
                onApply: store.applyProjectMigrationPreview,
                onRefresh: store.previewProjectMigration,
                onCancel: store.cancelProjectMigrationPreview
            )
        }
    }

    private func fontPreviewText(for node: OpenGraphiteNode) -> String {
        let candidateText = node.textContent ?? node.fallbackTextContent ?? ""
        let normalizedText = candidateText.trimmingCharacters(in: .whitespacesAndNewlines)
        if normalizedText.isEmpty {
            return OpenGraphiteFontLibrary.defaultSampleText
        }
        return normalizedText
    }
}

/// 論理名（日本語）: 描画実体Inspector control形式判定
/// 概要: 標準CSSの任意authored値をread-onlyにせず、専用controlで安全に表せる値とraw fieldへ渡す値を分類します。
enum RenderTargetInspectorControlStyle {
    /// 論理名（日本語）: object-fit図示control対応判定関数
    /// 処理概要: 図示済みkeywordまたは未設定値だけをglyph controlで扱い、global keywordや`var()`はraw編集へ渡します。
    ///
    /// - Parameter value: authoredまたはresolved `object-fit` 値。
    /// - Returns: glyph controlで値を損なわず編集できる場合は`true`。
    static func supportsObjectFitGlyph(_ value: String) -> Bool {
        let normalized = value.trimmingCharacters(in: .whitespacesAndNewlines).lowercased()
        return ["", "fill", "contain", "cover", "none", "scale-down"].contains(normalized)
    }

    /// 論理名（日本語）: stroke-width数値control対応判定関数
    /// 処理概要: unitlessまたはpxの単純数値だけをscrubberへ渡し、percentage、他のlength、関数値、custom propertyはraw編集へ渡します。
    ///
    /// - Parameter value: authoredまたはresolved `stroke-width` 値。
    /// - Returns: 数値・単位controlで値を損なわず編集できる場合は`true`。
    static func supportsStrokeWidthNumeric(_ value: String) -> Bool {
        let normalized = value.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !normalized.isEmpty else { return true }
        return normalized.range(
            of: #"^[+-]?(?:\d+(?:\.\d*)?|\.\d+)(?:px)?$"#,
            options: [.regularExpression, .caseInsensitive]
        ) != nil
    }
}

/// 論理名（日本語）: 描画実体provenance表示
/// 概要: wrapper の Inspector control が編集する実体 tag、保存 selector、computed value、cascade winner を表示します。
///
/// プロパティ:
/// - `target`: 表示する media / SVG / mask 実体。
private struct RenderTargetProvenanceView: View {
    var target: OpenGraphiteRenderTarget

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text("\(target.targetTagName) · \(target.targetLabel)")
                .font(.caption.monospaced())
                .foregroundStyle(.secondary)
                .textSelection(.enabled)
            if !target.computedValue.isEmpty {
                Text("Computed: \(target.computedValue)")
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
                    .textSelection(.enabled)
            }
            if !target.resolvedValue.isEmpty, target.resolvedValue != target.computedValue {
                Text("Resolved: \(target.resolvedValue)")
                    .font(.caption2)
                    .foregroundStyle(.tertiary)
                    .textSelection(.enabled)
            }
            if let winner = target.winnerTrace {
                let important = winner.important ? " !important" : ""
                Text("Source: \(winner.selector) · \(winner.authoredProperty)\(important)")
                    .font(.caption2.monospaced())
                    .foregroundStyle(.tertiary)
                    .textSelection(.enabled)
                if !winner.atRuleScope.isEmpty {
                    Text(winner.atRuleScope.joined(separator: " → "))
                        .font(.caption2.monospaced())
                        .foregroundStyle(.tertiary)
                        .textSelection(.enabled)
                }
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }
}

/// 論理名（日本語）: Chapterインスペクタービュー
/// 概要: HTML カード未選択時に、選択中 Chapter の階層情報を表示します。
///
/// プロパティ:
/// - `chapter`: 表示対象 Chapter。
/// - `referenceID`: agent 向け Chapter 参照 ID。
private struct ChapterInspectorView: View {
    var chapter: OpenGraphiteChapter
    var referenceID: String?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                ChapterSummaryPanel(chapter: chapter)

                InspectorSection(title: "Context", sectionID: .context) {
                    InspectorInfoRow(label: "id", value: chapter.id)
                    InspectorInfoRow(label: "title", value: chapter.title ?? "-")
                    InspectorInfoRow(label: "pages", value: "\(chapter.pages.count)")
                    InspectorInfoRow(label: "reference", value: referenceID ?? "-")
                }

                InspectorSection(title: "Pages", sectionID: .pages) {
                    if chapter.pages.isEmpty {
                        Text("No pages")
                            .font(.caption)
                            .foregroundStyle(.secondary)
                    } else {
                        VStack(alignment: .leading, spacing: 6) {
                            ForEach(chapter.pages, id: \.internalID) { page in
                                ChapterPageHierarchyRow(page: page)
                            }
                        }
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: Chapter概要パネル
/// 概要: Inspector 上部に選択 Chapter のアイコン、表示名、配下 page 数を表示します。
///
/// プロパティ:
/// - `chapter`: 表示対象 Chapter。
private struct ChapterSummaryPanel: View {
    var chapter: OpenGraphiteChapter

    var body: some View {
        HStack(spacing: 10) {
            OpenGraphiteIconView(icon: .chapterGroup, size: 16)
                .frame(width: 28, height: 28)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.accentFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))

            VStack(alignment: .leading, spacing: 2) {
                Text(chapter.displayName)
                    .font(.headline)
                    .lineLimit(1)
                Text("\(chapter.pages.count) pages")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer()
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
    }
}

/// 論理名（日本語）: Chapter配下ページ行
/// 概要: Chapter Inspector の Pages セクションで HTML カードの基本配置を表示します。
///
/// プロパティ:
/// - `page`: 表示する HTML page 定義。
private struct ChapterPageHierarchyRow: View {
    var page: OpenGraphitePage

    var body: some View {
        HStack(spacing: 9) {
            OpenGraphiteIconView(icon: .pageDocument, size: 14)
                .foregroundStyle(.secondary)
                .frame(width: 18, height: 18)

            VStack(alignment: .leading, spacing: 2) {
                Text(page.displayName)
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(.primary)
                    .lineLimit(1)
                Text(pageDetail)
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }

            Spacer(minLength: 0)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 7)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
    }

    private var pageDetail: String {
        "\(page.path) · \(page.canvas.resolutionLabel) · \(page.canvas.positionLabel)"
    }
}

/// 論理名（日本語）: アイコン属性選択ピッカー
/// 概要: icon node の library/source など、候補が固定される metadata をボタン群で編集します。
///
/// プロパティ:
/// - `label`: 表示する属性名。
/// - `value`: 現在の属性値。
/// - `options`: 選択可能な属性値。
/// - `onChange`: 値選択時に呼び出す処理。
private struct IconAttributeOptionPicker: View {
    var label: String
    var value: String
    var options: [String]
    var onChange: (String) -> Void

    var body: some View {
        HStack(spacing: 8) {
            Text(label)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .frame(minWidth: 60, idealWidth: 86, maxWidth: 96, alignment: .leading)

            HStack(spacing: 4) {
                ForEach(options, id: \.self) { option in
                    Button {
                        guard option != value else { return }
                        onChange(option)
                    } label: {
                        Text(option)
                            .font(.caption)
                            .lineLimit(1)
                            .minimumScaleFactor(0.82)
                            .frame(maxWidth: .infinity)
                            .padding(.horizontal, 6)
                            .padding(.vertical, 6)
                            .background(
                                RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                                    .fill(value == option ? EditorColumnStyle.selectedRowFill : Color.clear)
                            )
                            .overlay(
                                RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                                    .stroke(value == option ? Color.accentColor.opacity(0.45) : EditorColumnStyle.separatorColor, lineWidth: 1)
                            )
                    }
                    .buttonStyle(.plain)
                }
            }
            .frame(maxWidth: .infinity)
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: コンポーネント継承元セクション
/// 概要: 選択中 instance が参照する component master の名称、場所、移動操作を表示します。
///
/// プロパティ:
/// - `source`: 表示する component master 情報。
/// - `onReveal`: component master canvas へ移動する処理。
private struct ComponentSourceSection: View {
    var source: OpenGraphiteComponentSource
    var onReveal: () -> Void

    var body: some View {
        InspectorSection(title: "Component", sectionID: .component) {
            InspectorInfoRow(label: "name", value: source.componentID)
            InspectorInfoRow(label: "location", value: source.locationLabel)
            InspectorInfoRow(label: "path", value: source.componentPagePath)
            InspectorInfoRow(label: "canvas", value: source.canvasLabel)

            Button(action: onReveal) {
                HStack(spacing: 6) {
                    Image(systemName: "arrow.right.square")
                    Text("Go to Component")
                    Spacer()
                }
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 9)
                .padding(.vertical, 7)
                .frame(maxWidth: .infinity)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                .overlay(
                    RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                        .stroke(Color.accentColor.opacity(0.24), lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
            .help("Component master を表示")
        }
    }
}

/// 論理名（日本語）: Node inspection参照状態パネル
/// 概要: optional annotation、stable/session reference、read-only状態を表示し、明示adoptionのdry-run入口を提供します。
///
/// プロパティ:
/// - `node`: 表示対象のinspection node。
/// - `onAdoptNode`: node単体のdry-runを開始する処理。
/// - `onAdoptSubtree`: subtreeのdry-runを開始する処理。
private struct NodeInspectionStatusPanel: View {
    var node: OpenGraphiteNode
    var onAdoptNode: () -> Void
    var onAdoptSubtree: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(spacing: 7) {
                Image(systemName: node.hasStableReference ? "link.circle.fill" : "clock.arrow.circlepath")
                    .foregroundStyle(node.hasStableReference ? Color.green : Color.orange)
                Text(node.hasStableReference ? "Stable reference" : "Session reference · Read only")
                    .font(.caption.weight(.semibold))
                Spacer()
                Text(node.annotationStatus.rawValue)
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
            }

            Text(node.reference)
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(2)
                .textSelection(.enabled)

            if let selector = node.locator?.selector {
                InspectorInfoRow(label: "selector", value: selector)
            } else if let domPath = node.locator?.domPath, !domPath.isEmpty {
                InspectorInfoRow(label: "DOM path", value: domPath)
            }

            if node.canAdoptIdentity {
                HStack(spacing: 8) {
                    Button("Adopt Node…", action: onAdoptNode)
                    Button("Adopt Subtree…", action: onAdoptSubtree)
                }
                .buttonStyle(.bordered)
                .controlSize(.small)
            }
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
    }
}

/// 論理名（日本語）: Node adoption差分確認シート
/// 概要: dry-runのunified diffとdiagnosticsを表示し、ユーザーの明示操作でだけsource applyを実行します。
///
/// プロパティ:
/// - `preview`: Storeが保持するdry-run結果。
/// - `onApply`: 確認済み差分を適用する処理。
/// - `onCancel`: sourceを変更せず閉じる処理。
private struct NodeAdoptionPreviewSheet: View {
    var preview: OpenGraphiteNodeAdoptionPreview
    var onApply: () -> Void
    var onCancel: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Adopt \(preview.displayName)")
                .font(.title3.weight(.semibold))
            Text(preview.scope == .subtree
                ? "このnodeとsubtreeへoptional identityを追加します。"
                : "このnodeへoptional identityを追加します。")
                .font(.callout)
                .foregroundStyle(.secondary)

            Text(preview.path)
                .font(.caption.monospaced())
                .foregroundStyle(.secondary)
                .textSelection(.enabled)

            if !preview.diagnostics.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(Array(preview.diagnostics.enumerated()), id: \.offset) { _, diagnostic in
                        Text("[\(diagnostic.severity.rawValue)] \(diagnostic.message)")
                            .font(.caption)
                            .foregroundStyle(diagnostic.severity == .error ? Color.red : Color.secondary)
                    }
                }
            }

            ScrollView([.horizontal, .vertical]) {
                Text(preview.unifiedDiff.isEmpty ? "変更はありません。" : preview.unifiedDiff)
                    .font(.system(.caption, design: .monospaced))
                    .textSelection(.enabled)
                    .frame(maxWidth: .infinity, alignment: .topLeading)
                    .padding(10)
            }
            .frame(minWidth: 640, minHeight: 320)
            .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 8))

            HStack {
                Spacer()
                Button("キャンセル", action: onCancel)
                    .keyboardShortcut(.cancelAction)
                Button("Apply Adoption", action: onApply)
                    .keyboardShortcut(.defaultAction)
                    .disabled(!preview.changed || preview.diagnostics.contains { $0.severity == .error })
            }
        }
        .padding(20)
    }
}

/// 論理名（日本語）: Project migration差分確認シート
/// 概要: 明示dry-runのmulti-file diffとdiagnosticsを表示し、確認済みproposalだけをApplyへ渡します。
///
/// プロパティ:
/// - `preview`: Storeが保持するProject migration dry-runまたは失敗結果。
/// - `onApply`: 確認済みproposalを適用する処理。
/// - `onRefresh`: stale sourceから新しいdry-run proposalを作る処理。
/// - `onCancel`: sourceを変更せずsheetを閉じる処理。
private struct ProjectMigrationPreviewSheet: View {
    var preview: OpenGraphiteProjectMigrationPreview
    var onApply: () -> Void
    var onRefresh: () -> Void
    var onCancel: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Migrate Web Contract")
                .font(.title3.weight(.semibold))
            Text("\(preview.sourceContractVersion) → \(preview.targetContractVersion) · \(preview.diffs.count) source file(s)")
                .font(.callout)
                .foregroundStyle(.secondary)

            if preview.isStale {
                Label(
                    "Sourceがdry-run後に変更されました。ApplyせずPreviewを更新してください。",
                    systemImage: "arrow.triangle.2.circlepath.circle.fill"
                )
                .font(.caption.weight(.semibold))
                .foregroundStyle(Color.orange)
            }

            if !preview.diagnostics.isEmpty {
                VStack(alignment: .leading, spacing: 4) {
                    ForEach(Array(preview.diagnostics.enumerated()), id: \.offset) { _, diagnostic in
                        Text("[\(diagnostic.severity.rawValue)] \(diagnostic.code): \(diagnostic.message)")
                            .font(.caption)
                            .foregroundStyle(diagnostic.severity == .error ? Color.red : Color.secondary)
                    }
                }
            }

            ScrollView([.horizontal, .vertical]) {
                LazyVStack(alignment: .leading, spacing: 14) {
                    if preview.diffs.isEmpty {
                        Text("変更はありません。")
                            .foregroundStyle(.secondary)
                    } else {
                        ForEach(Array(preview.diffs.enumerated()), id: \.offset) { _, diff in
                            VStack(alignment: .leading, spacing: 6) {
                                Text(diff.path)
                                    .font(.caption.weight(.semibold).monospaced())
                                    .foregroundStyle(.secondary)
                                    .textSelection(.enabled)
                                Text(diff.unifiedDiff)
                                    .font(.system(.caption, design: .monospaced))
                                    .textSelection(.enabled)
                            }
                        }
                    }
                }
                .frame(maxWidth: .infinity, alignment: .topLeading)
                .padding(10)
            }
            .frame(minWidth: 680, minHeight: 360)
            .background(Color(nsColor: .textBackgroundColor), in: RoundedRectangle(cornerRadius: 8))

            HStack {
                Spacer()
                Button("キャンセル", action: onCancel)
                    .keyboardShortcut(.cancelAction)
                if preview.isStale || preview.diagnostics.contains(where: { $0.severity == .error }) {
                    Button("Refresh Preview", action: onRefresh)
                        .keyboardShortcut(.defaultAction)
                } else {
                    Button("Apply Migration", action: onApply)
                        .keyboardShortcut(.defaultAction)
                        .disabled(!preview.canApply)
                }
            }
        }
        .padding(20)
    }
}

/// 論理名（日本語）: ノード概要パネル
/// 概要: Inspector 上部に選択ノードのアイコン、タグ名、詳細行を表示します。
///
/// プロパティ:
/// - `node`: 表示対象の選択ノード。
private struct NodeSummaryPanel: View {
    var node: OpenGraphiteNode

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: iconName)
                .font(.system(size: 16, weight: .semibold))
                .frame(width: 28, height: 28)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.accentFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))

            VStack(alignment: .leading, spacing: 2) {
                Text(node.tagName)
                    .font(.headline)
                    .lineLimit(1)
                Text(node.detailLine)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
            }

            Spacer()
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
    }

    private var iconName: String {
        switch node.presentationHint {
        case .text:
            return "textformat"
        case .control:
            return "button.programmable"
        case .media:
            return "photo"
        case .icon:
            return "star"
        case .page:
            return "doc.text"
        case .container:
            return "number.square"
        case .generic:
            return "curlybraces"
        }
    }
}

/// 論理名（日本語）: Animationインスペクターセクション
/// 概要: 選択ノードの CSS animation longhand / shorthand declaration を編集します。
///
/// プロパティ:
/// - `node`: 表示対象の選択ノード。
/// - `onUpdate`: CSS declaration 更新時に呼び出す処理。
private struct AnimationInspectorSection: View {
    var node: OpenGraphiteNode
    var onUpdate: (String, String) -> Void

    var body: some View {
        InspectorSection(title: "Animation", sectionID: .animation) {
            CSSVariableField(key: "animation-name", value: value("animation-name")) { value in
                onUpdate("animation-name", value)
            }
            .id("\(node.id)-animation-name")

            InspectorFieldGrid {
                CSSVariableField(key: "animation-duration", value: value("animation-duration")) { value in
                    onUpdate("animation-duration", value)
                }
                .id("\(node.id)-animation-duration")

                CSSVariableField(key: "animation-delay", value: value("animation-delay")) { value in
                    onUpdate("animation-delay", value)
                }
                .id("\(node.id)-animation-delay")
            }

            CSSVariableField(key: "animation-timing-function", value: value("animation-timing-function")) { value in
                onUpdate("animation-timing-function", value)
            }
            .id("\(node.id)-animation-timing-function")

            InspectorFieldGrid {
                CSSVariableField(key: "animation-iteration-count", value: value("animation-iteration-count")) { value in
                    onUpdate("animation-iteration-count", value)
                }
                .id("\(node.id)-animation-iteration-count")

                CSSEnumVariableField(
                    key: "animation-fill-mode",
                    value: value("animation-fill-mode"),
                    options: ["none", "forwards", "backwards", "both"]
                ) { value in
                    onUpdate("animation-fill-mode", value)
                }
                .id("\(node.id)-animation-fill-mode")
            }

            InspectorFieldGrid {
                CSSEnumVariableField(
                    key: "animation-direction",
                    value: value("animation-direction"),
                    options: ["normal", "reverse", "alternate", "alternate-reverse"]
                ) { value in
                    onUpdate("animation-direction", value)
                }
                .id("\(node.id)-animation-direction")

                CSSEnumVariableField(
                    key: "animation-play-state",
                    value: value("animation-play-state"),
                    options: ["running", "paused"]
                ) { value in
                    onUpdate("animation-play-state", value)
                }
                .id("\(node.id)-animation-play-state")
            }

            CSSVariableField(key: "animation", value: value("animation")) { value in
                onUpdate("animation", value)
            }
            .id("\(node.id)-animation")
        }
    }

    private func value(_ key: String) -> String {
        node.cssVariables[key] ?? ""
    }
}

/// 論理名（日本語）: Scroll Timelineインスペクターセクション
/// 概要: CSS Scroll-driven Animations の timeline、range、named timeline declaration を編集します。
///
/// プロパティ:
/// - `node`: 表示対象の選択ノード。
/// - `appliedParentContext`: 選択ノードに効く親側 animation / timeline declaration。
/// - `onUpdate`: CSS declaration 更新時に呼び出す処理。
private struct ScrollTimelineInspectorSection: View {
    var node: OpenGraphiteNode
    var appliedParentContext: OpenGraphiteAppliedAnimationContext?
    var onUpdate: (String, String) -> Void

    var body: some View {
        InspectorSection(title: "Scroll Timeline", sectionID: .scrollTimeline) {
            if let appliedParentContext {
                AppliedParentAnimationContextPanel(context: appliedParentContext)
            }

            CSSAnimationTimelineVariableField(key: "animation-timeline", value: value("animation-timeline")) { value in
                onUpdate("animation-timeline", value)
            }
            .id("\(node.id)-animation-timeline")

            InspectorFieldGrid {
                CSSVariableField(key: "animation-range-start", value: value("animation-range-start")) { value in
                    onUpdate("animation-range-start", value)
                }
                .id("\(node.id)-animation-range-start")

                CSSVariableField(key: "animation-range-end", value: value("animation-range-end")) { value in
                    onUpdate("animation-range-end", value)
                }
                .id("\(node.id)-animation-range-end")
            }

            CSSVariableField(key: "animation-range", value: value("animation-range")) { value in
                onUpdate("animation-range", value)
            }
            .id("\(node.id)-animation-range")

            CSSVariableField(key: "timeline-scope", value: value("timeline-scope")) { value in
                onUpdate("timeline-scope", value)
            }
            .id("\(node.id)-timeline-scope")

            InspectorFieldGrid {
                CSSVariableField(key: "scroll-timeline-name", value: value("scroll-timeline-name")) { value in
                    onUpdate("scroll-timeline-name", value)
                }
                .id("\(node.id)-scroll-timeline-name")

                CSSEnumVariableField(
                    key: "scroll-timeline-axis",
                    value: value("scroll-timeline-axis"),
                    options: CSSAnimationTimelineValue.axes
                ) { value in
                    onUpdate("scroll-timeline-axis", value)
                }
                .id("\(node.id)-scroll-timeline-axis")
            }

            CSSVariableField(key: "scroll-timeline", value: value("scroll-timeline")) { value in
                onUpdate("scroll-timeline", value)
            }
            .id("\(node.id)-scroll-timeline")

            InspectorFieldGrid {
                CSSVariableField(key: "view-timeline-name", value: value("view-timeline-name")) { value in
                    onUpdate("view-timeline-name", value)
                }
                .id("\(node.id)-view-timeline-name")

                CSSEnumVariableField(
                    key: "view-timeline-axis",
                    value: value("view-timeline-axis"),
                    options: CSSAnimationTimelineValue.axes
                ) { value in
                    onUpdate("view-timeline-axis", value)
                }
                .id("\(node.id)-view-timeline-axis")
            }

            CSSVariableField(key: "view-timeline-inset", value: value("view-timeline-inset")) { value in
                onUpdate("view-timeline-inset", value)
            }
            .id("\(node.id)-view-timeline-inset")

            CSSVariableField(key: "view-timeline", value: value("view-timeline")) { value in
                onUpdate("view-timeline", value)
            }
            .id("\(node.id)-view-timeline")
        }
    }

    private func value(_ key: String) -> String {
        node.cssVariables[key] ?? ""
    }
}

/// 論理名（日本語）: 適用親アニメーション表示パネル
/// 概要: 選択ノードの祖先に設定されている animation / timeline declaration を読み取り専用で表示します。
///
/// プロパティ:
/// - `context`: 表示する親オブジェクトの animation context。
private struct AppliedParentAnimationContextPanel: View {
    var context: OpenGraphiteAppliedAnimationContext

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            HStack(alignment: .center, spacing: 8) {
                Image(systemName: "arrow.up")
                    .font(.caption.weight(.semibold))
                    .foregroundStyle(Color.accentColor)
                    .frame(width: 18, height: 18)
                    .background(EditorColumnStyle.accentFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))

                VStack(alignment: .leading, spacing: 2) {
                    Text("Applied Parent")
                        .font(.caption.weight(.semibold))
                        .foregroundStyle(.primary)
                        .lineLimit(1)
                    Text(parentDetail)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                        .truncationMode(.middle)
                }

                Spacer(minLength: 0)
            }

            VStack(alignment: .leading, spacing: 5) {
                ForEach(context.declarations) { declaration in
                    AppliedParentAnimationDeclarationRow(declaration: declaration)
                }
            }
        }
        .padding(8)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(Color.accentColor.opacity(0.24), lineWidth: 1)
        )
    }

    private var parentDetail: String {
        let base = "\(context.sourceLabel) · \(context.tagName)"
        guard !context.matchedTimelineNames.isEmpty else {
            return base
        }
        return "\(base) · \(context.matchedTimelineNames.joined(separator: ", "))"
    }
}

/// 論理名（日本語）: 適用親アニメーション宣言行
/// 概要: 親オブジェクトから見つかった CSS declaration を狭幅でも崩れにくい縦積みで表示します。
///
/// プロパティ:
/// - `declaration`: 表示する CSS declaration。
private struct AppliedParentAnimationDeclarationRow: View {
    var declaration: OpenGraphiteAppliedAnimationDeclaration

    var body: some View {
        VStack(alignment: .leading, spacing: 2) {
            Text(declaration.key)
                .font(.caption2.weight(.semibold))
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)

            Text(declaration.value)
                .font(.caption.monospaced().weight(.semibold))
                .foregroundStyle(.primary)
                .textSelection(.enabled)
                .lineLimit(1)
                .truncationMode(.middle)
                .frame(maxWidth: .infinity, alignment: .leading)
        }
        .padding(.horizontal, 7)
        .padding(.vertical, 6)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.rowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
    }
}

/// 論理名（日本語）: ページキャンバス入力値
/// 概要: Inspector で編集するページのキャンバス座標と解像度をまとめます。
///
/// プロパティ:
/// - `x`: キャンバス上の X 座標。
/// - `y`: キャンバス上の Y 座標。
/// - `width`: ページプレビュー幅。
/// - `height`: ページプレビュー高さ。
/// - `name`: フロー解決に使う配置名。名前なしは空文字です。
/// - `previewContext`: エディター内 preview に注入する runtime Mock State。
private struct PageCanvasInput: Equatable {
    var x: Double
    var y: Double
    var width: Double
    var height: Double
    var name: String
    var previewContext: OpenGraphitePreviewContext

    /// 論理名（日本語）: ページキャンバス入力値初期化関数
    /// 処理概要: `OpenGraphiteCanvas` から Inspector 入力比較用の値を生成します。
    ///
    /// - Parameter canvas: 入力値へ変換するキャンバス定義。
    init(canvas: OpenGraphiteCanvas) {
        x = canvas.x
        y = canvas.y
        width = canvas.width
        height = canvas.height
        name = Self.normalizedName(canvas.name)
        previewContext = canvas.previewContext
    }

    /// 論理名（日本語）: ページキャンバス入力値初期化関数
    /// 処理概要: パース済みの各数値と preview Mock State から Inspector 入力値を生成します。
    ///
    /// - Parameters:
    ///   - x: キャンバス上の X 座標。
    ///   - y: キャンバス上の Y 座標。
    ///   - width: ページプレビュー幅。
    ///   - height: ページプレビュー高さ。
    ///   - name: フロー解決に使う配置名。
    ///   - previewContext: エディター内 preview に注入する runtime Mock State。
    init(
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        name: String,
        previewContext: OpenGraphitePreviewContext
    ) {
        self.x = x
        self.y = y
        self.width = width
        self.height = height
        self.name = Self.normalizedName(name)
        self.previewContext = previewContext
    }

    /// 論理名（日本語）: ページキャンバス配置名正規化関数
    /// 処理概要: 入力された配置名の前後空白を除去し、空なら空文字へ変換します。
    ///
    /// - Parameter name: 正規化する配置名。
    /// - Returns: 比較・保存用の配置名。
    private static func normalizedName(_ name: String) -> String {
        name.trimmingCharacters(in: .whitespacesAndNewlines)
    }
}

/// 論理名（日本語）: ページキャンバス寸法軸
/// 概要: アスペクト比ロック時に編集された寸法の軸を表します。
///
/// 定義内容:
/// - `width`: 幅を編集した状態。
/// - `height`: 高さを編集した状態。
private enum PageCanvasDimension {
    case width
    case height
}

/// 論理名（日本語）: Preview mock state draft
/// 概要: Inspector 上で編集中の runtime mock state override 1 行を表します。
///
/// プロパティ:
/// - `id`: SwiftUI の行識別子。
/// - `name`: runtime が参照する parameter 名。
/// - `value`: override 値。空文字も有効な注入値です。
/// - `isOverrideEnabled`: preview へ注入するか。
private struct PreviewMockFieldDraft: Identifiable, Equatable {
    var id = UUID()
    var name: String
    var value: String
    var isOverrideEnabled: Bool
}

/// 論理名（日本語）: ページインスペクタービュー
/// 概要: 選択ページの HTML 相対パス、解像度、キャンバス配置を表示・編集します。
///
/// プロパティ:
/// - `page`: 表示・編集対象のページ。
/// - `htmlDocumentContext`: HTML 正本の `<html>` attribute と binding metadata。
/// - `i18nInspection`: 実装資源から検出した i18n runtime 設定。
/// - `localeTypography`: ページroot selectorに保存された標準`font-family`と`:lang()`宣言。
/// - `onOpenI18nRuntime`: Project 依存性の i18n runtime 選択へ移動する処理。
/// - `onUpdateLocaleTypography`: defaultまたはlocale別の標準`font-family`を保存する処理。
/// - `onSelectLocaleFontCandidate`: フォント候補と必要なstylesheetを保存する処理。
/// - `onCommit`: 有効なキャンバス入力を適用する処理。
private struct PageInspectorView: View {
    var page: OpenGraphitePage
    var htmlDocumentContext: OpenGraphiteHTMLDocumentContext
    var i18nInspection: OpenGraphiteI18nRuntimeInspection?
    var localeTypography: OpenGraphiteLocaleTypographyListResult?
    var onOpenI18nRuntime: () -> Void
    var onUpdateLocaleTypography: (String?, String) -> Void
    var onSelectLocaleFontCandidate: (String?, OpenGraphiteFontCandidate) -> Void
    var onCommit: (Double, Double, Double, Double, String, OpenGraphitePreviewContext, OpenGraphiteHTMLDocumentContext) -> Void

    @State private var nameDraft: String
    @State private var xDraft: String
    @State private var yDraft: String
    @State private var widthDraft: String
    @State private var heightDraft: String
    @State private var langSourceDraft: OpenGraphiteHTMLLangSource
    @State private var langValueDraft: String
    @State private var langFieldDraft: String
    @State private var dirSourceDraft: OpenGraphiteHTMLDirSource
    @State private var dirValueDraft: String
    @State private var dirFieldDraft: String
    @State private var mockFieldDrafts: [PreviewMockFieldDraft]
    @State private var isAspectRatioLocked: Bool
    @State private var lockedAspectRatio: PageCanvasAspectRatio?

    /// 論理名（日本語）: ページインスペクター初期化関数
    /// 処理概要: 選択ページの現在キャンバス値を入力欄の初期値として保持します。
    ///
    /// - Parameters:
    ///   - page: 表示・編集対象のページ。
    ///   - htmlDocumentContext: HTML 正本の `<html>` attribute と binding metadata。
    ///   - i18nInspection: 実装資源から検出した i18n runtime 設定。
    ///   - localeTypography: ページroot selectorに保存された標準`font-family`と`:lang()`宣言。
    ///   - onOpenI18nRuntime: Project 依存性の i18n runtime 選択へ移動する処理。
    ///   - onUpdateLocaleTypography: defaultまたはlocale別の標準`font-family`を保存する処理。
    ///   - onSelectLocaleFontCandidate: フォント候補と必要なstylesheetを保存する処理。
    ///   - onCommit: 有効なキャンバス入力を適用する処理。
    init(
        page: OpenGraphitePage,
        htmlDocumentContext: OpenGraphiteHTMLDocumentContext,
        i18nInspection: OpenGraphiteI18nRuntimeInspection?,
        localeTypography: OpenGraphiteLocaleTypographyListResult?,
        onOpenI18nRuntime: @escaping () -> Void,
        onUpdateLocaleTypography: @escaping (String?, String) -> Void,
        onSelectLocaleFontCandidate: @escaping (String?, OpenGraphiteFontCandidate) -> Void,
        onCommit: @escaping (Double, Double, Double, Double, String, OpenGraphitePreviewContext, OpenGraphiteHTMLDocumentContext) -> Void
    ) {
        self.page = page
        self.htmlDocumentContext = htmlDocumentContext
        self.i18nInspection = i18nInspection
        self.localeTypography = localeTypography
        self.onOpenI18nRuntime = onOpenI18nRuntime
        self.onUpdateLocaleTypography = onUpdateLocaleTypography
        self.onSelectLocaleFontCandidate = onSelectLocaleFontCandidate
        self.onCommit = onCommit
        _nameDraft = State(initialValue: page.canvas.displayName ?? "")
        _xDraft = State(initialValue: Self.draftText(for: page.canvas.x))
        _yDraft = State(initialValue: Self.draftText(for: page.canvas.y))
        _widthDraft = State(initialValue: Self.draftText(for: page.canvas.width))
        _heightDraft = State(initialValue: Self.draftText(for: page.canvas.height))
        _langSourceDraft = State(initialValue: htmlDocumentContext.langSource)
        _langValueDraft = State(initialValue: htmlDocumentContext.langValue)
        _langFieldDraft = State(initialValue: htmlDocumentContext.langField)
        _dirSourceDraft = State(initialValue: htmlDocumentContext.dirSource)
        _dirValueDraft = State(initialValue: htmlDocumentContext.dirValue)
        _dirFieldDraft = State(initialValue: htmlDocumentContext.dirField)
        let injectableMockFieldNames = Self.injectableMockFieldNames(
            langSource: htmlDocumentContext.langSource,
            langField: htmlDocumentContext.langField,
            dirSource: htmlDocumentContext.dirSource,
            dirField: htmlDocumentContext.dirField,
            i18nLocaleField: i18nInspection?.localeField,
            fieldMocks: page.canvas.previewContext.fieldMocks
        )
        _mockFieldDrafts = State(initialValue: Self.mockFieldDrafts(
            for: page.canvas.previewContext.fieldMocks,
            injectableFieldNames: injectableMockFieldNames
        ))
        _isAspectRatioLocked = State(initialValue: false)
        _lockedAspectRatio = State(initialValue: PageCanvasAspectRatio(width: page.canvas.width, height: page.canvas.height))
    }

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                PageSummaryPanel(page: page)

                InspectorSection(title: "Context", sectionID: .context) {
                    InspectorInfoRow(label: "path", value: page.path)
                    InspectorInfoRow(label: "name", value: page.canvas.displayName ?? "-")
                    InspectorInfoRow(label: "resolution", value: page.canvas.resolutionLabel)
                    InspectorInfoRow(label: "position", value: page.canvas.positionLabel)
                    InspectorInfoRow(label: "html lang", value: htmlDocumentContext.langValue.isEmpty ? "-" : htmlDocumentContext.langValue)
                    InspectorInfoRow(label: "text dir", value: htmlDocumentContext.dirValue.isEmpty ? "-" : htmlDocumentContext.dirValue)
                }

                InspectorSection(title: "HTML Document", sectionID: .htmlDocument) {
                    HTMLLangDocumentEditor(
                        source: $langSourceDraft,
                        value: $langValueDraft,
                        field: $langFieldDraft,
                        onSubmit: commitIfValid
                    )

                    HTMLDirDocumentEditor(
                        source: $dirSourceDraft,
                        value: $dirValueDraft,
                        field: $dirFieldDraft,
                        isInvalidValue: isInvalidDirectionDraft,
                        onSubmit: commitIfValid
                    )
                }

                InspectorSection(title: "I18n Runtime", sectionID: .i18nRuntime) {
                    I18nRuntimeSummarySection(
                        inspection: i18nInspection,
                        onOpenProjectResource: onOpenI18nRuntime
                    )
                }

                InspectorSection(title: "Locale Typography", sectionID: .localeTypography) {
                    LocaleTypographyFontSection(
                        typography: localeTypography,
                        htmlDocumentContext: htmlDocumentContext,
                        previewContext: page.canvas.previewContext,
                        i18nInspection: i18nInspection,
                        onCommit: onUpdateLocaleTypography,
                        onSelectCandidate: onSelectLocaleFontCandidate
                    )
                }

                InspectorSection(title: "Mock State", sectionID: .mockState) {
                    PreviewMockStateEditor(entries: $mockFieldDrafts, onSubmit: commitIfValid)
                }

                InspectorSection(title: "Canvas", sectionID: .canvas) {
                    OptionalCanvasNameField(
                        label: "Name",
                        text: $nameDraft,
                        onSubmit: commitIfValid
                    )

                    InspectorFieldGrid {
                        RequiredCanvasNumberField(
                            label: "X",
                            text: $xDraft,
                            isInvalid: isInvalidDraft(xDraft),
                            onSubmit: commitIfValid
                        )

                        RequiredCanvasNumberField(
                            label: "Y",
                            text: $yDraft,
                            isInvalid: isInvalidDraft(yDraft),
                            onSubmit: commitIfValid
                        )
                    }

                    InspectorLinkedParameterGroup(isActive: isAspectRatioLocked) {
                        HStack(alignment: .bottom, spacing: 8) {
                            RequiredCanvasNumberField(
                                label: "W",
                                text: widthBinding,
                                isInvalid: isInvalidDraft(widthDraft, requiresPositive: true),
                                showsRelationship: isAspectRatioLocked,
                                onSubmit: commitIfValid
                            )

                            InspectorLinkedParameterButton(
                                isOn: isAspectRatioLocked,
                                label: "Canvas のアスペクト比ロック",
                                activeHelp: "アスペクト比ロックを解除",
                                inactiveHelp: "アスペクト比をロック",
                                action: toggleAspectRatioLock
                            )
                            .padding(.bottom, 1)

                            RequiredCanvasNumberField(
                                label: "H",
                                text: heightBinding,
                                isInvalid: isInvalidDraft(heightDraft, requiresPositive: true),
                                showsRelationship: isAspectRatioLocked,
                                onSubmit: commitIfValid
                            )
                        }
                    }

                    if let validationMessage {
                        Text(validationMessage)
                            .font(.caption2)
                            .foregroundStyle(Color.red)
                            .fixedSize(horizontal: false, vertical: true)
                    }

                    Button(action: commitIfValid) {
                        HStack(spacing: 6) {
                            Image(systemName: "checkmark")
                            Text("Apply")
                        }
                        .font(.caption.weight(.semibold))
                        .frame(maxWidth: .infinity)
                        .padding(.vertical, 7)
                        .foregroundStyle(canCommit ? Color.white : Color.secondary)
                        .background(
                            RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                                .fill(canCommit ? Color.accentColor : EditorColumnStyle.elevatedRowFill)
                        )
                    }
                    .buttonStyle(.plain)
                    .disabled(!canCommit)
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
        .frame(maxWidth: .infinity)
        .onChange(of: page.canvas) { _, nextCanvas in
            resetDrafts(with: nextCanvas)
        }
        .onChange(of: htmlDocumentContext) { _, nextContext in
            resetHTMLDocumentDrafts(with: nextContext)
        }
        .onChange(of: i18nInspection) { _, _ in
            synchronizeMockFieldDrafts()
        }
        .onChange(of: langSourceDraft) { _, _ in
            synchronizeMockFieldDrafts()
        }
        .onChange(of: langFieldDraft) { _, _ in
            synchronizeMockFieldDrafts()
        }
        .onChange(of: dirSourceDraft) { _, _ in
            synchronizeMockFieldDrafts()
        }
        .onChange(of: dirFieldDraft) { _, _ in
            synchronizeMockFieldDrafts()
        }
    }

    private var widthBinding: Binding<String> {
        Binding(
            get: { widthDraft },
            set: { newValue in
                applyDimensionDraft(newValue, editedDimension: .width)
            }
        )
    }

    private var heightBinding: Binding<String> {
        Binding(
            get: { heightDraft },
            set: { newValue in
                applyDimensionDraft(newValue, editedDimension: .height)
            }
        )
    }

    private var normalizedDrafts: [String] {
        [
            xDraft.trimmingCharacters(in: .whitespacesAndNewlines),
            yDraft.trimmingCharacters(in: .whitespacesAndNewlines),
            widthDraft.trimmingCharacters(in: .whitespacesAndNewlines),
            heightDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        ]
    }

    private var normalizedNameDraft: String {
        nameDraft.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var parsedInput: PageCanvasInput? {
        guard validationMessage == nil else { return nil }
        let values = normalizedDrafts
        guard let x = Double(values[0]),
              let y = Double(values[1]),
              let width = Double(values[2]),
              let height = Double(values[3])
        else {
            return nil
        }
        guard let previewContext = parsedPreviewContext else {
            return nil
        }
        return PageCanvasInput(
            x: x,
            y: y,
            width: width,
            height: height,
            name: normalizedNameDraft,
            previewContext: previewContext
        )
    }

    private var validationMessage: String? {
        let values = normalizedDrafts
        guard !values.contains(where: \.isEmpty) else {
            return "X / Y / Width / Height はすべて入力必須です。"
        }
        guard let x = Double(values[0]),
              let y = Double(values[1]),
              let width = Double(values[2]),
              let height = Double(values[3])
        else {
            return "キャンバス配置には数値を入力してください。"
        }
        guard [x, y, width, height].allSatisfy(\.isFinite) else {
            return "キャンバス配置には有限の数値を入力してください。"
        }
        guard width > 0, height > 0 else {
            return "Width / Height は 0 より大きい数値が必要です。"
        }
        guard parsedHTMLDocumentContext != nil else {
            if langSourceDraft == .binding && normalizedLangFieldDraft.isEmpty {
                return "HTML Lang の Binding には Field が必要です。"
            }
            if dirSourceDraft == .binding && normalizedDirFieldDraft.isEmpty {
                return "Text Dir の Binding には Field が必要です。"
            }
            return "HTML Document の入力が不正です。"
        }
        if isInvalidDirectionDraft {
            return "Text Dir は ltr / rtl / auto のいずれか、または空にしてください。"
        }
        if parsedFieldMocks == nil {
            return "Mock State は ON の行に一意な parameter 名が必要です。"
        }
        return nil
    }

    private var canCommit: Bool {
        guard let parsedInput,
              let parsedHTMLDocumentContext
        else {
            return false
        }
        return parsedInput != PageCanvasInput(canvas: page.canvas)
            || parsedHTMLDocumentContext != htmlDocumentContext
    }

    private var currentDraftAspectRatio: PageCanvasAspectRatio? {
        let widthValue = widthDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        let heightValue = heightDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard let width = Double(widthValue),
              let height = Double(heightValue)
        else {
            return nil
        }
        return PageCanvasAspectRatio(width: width, height: height)
    }

    private var parsedPreviewContext: OpenGraphitePreviewContext? {
        guard let fieldMocks = parsedFieldMocks else {
            return nil
        }
        return OpenGraphitePreviewContext(
            fieldMocks: fieldMocks,
            placementMocks: page.canvas.previewContext.placementMocks
        )
    }

    private var parsedHTMLDocumentContext: OpenGraphiteHTMLDocumentContext? {
        guard !isInvalidDirectionDraft else { return nil }
        guard langSourceDraft != .binding || !normalizedLangFieldDraft.isEmpty else { return nil }
        guard dirSourceDraft != .binding || !normalizedDirFieldDraft.isEmpty else { return nil }
        return OpenGraphiteHTMLDocumentContext(
            langSource: langSourceDraft,
            langValue: langValueDraft,
            langField: langFieldDraft,
            dirSource: dirSourceDraft,
            dirValue: dirValueDraft,
            dirField: dirFieldDraft
        )
    }

    private var parsedFieldMocks: [String: String]? {
        var result: [String: String] = [:]
        for entry in mockFieldDrafts {
            let name = entry.name.trimmingCharacters(in: .whitespacesAndNewlines)
            let value = entry.value.trimmingCharacters(in: .whitespacesAndNewlines)
            guard entry.isOverrideEnabled else { continue }
            guard !name.isEmpty, result[name] == nil else { return nil }
            result[name] = value
        }
        return result
    }

    private var isInvalidDirectionDraft: Bool {
        let direction = dirValueDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        return !direction.isEmpty && !["ltr", "rtl", "auto"].contains(direction)
    }

    private var normalizedLangFieldDraft: String {
        langFieldDraft.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var normalizedDirFieldDraft: String {
        dirFieldDraft.trimmingCharacters(in: .whitespacesAndNewlines)
    }

    private var currentInjectableMockFieldNames: [String] {
        Self.injectableMockFieldNames(
            langSource: langSourceDraft,
            langField: langFieldDraft,
            dirSource: dirSourceDraft,
            dirField: dirFieldDraft,
            i18nLocaleField: i18nInspection?.localeField,
            fieldMocks: page.canvas.previewContext.fieldMocks
        )
    }

    /// 論理名（日本語）: ページキャンバス寸法入力反映関数
    /// 処理概要: W/H の一方が編集されたとき、アスペクト比ロック中なら他方を同じ比率で更新します。
    ///
    /// - Parameters:
    ///   - newValue: 編集された入力文字列。
    ///   - editedDimension: 編集元の寸法軸。
    private func applyDimensionDraft(_ newValue: String, editedDimension: PageCanvasDimension) {
        switch editedDimension {
        case .width:
            widthDraft = newValue
        case .height:
            heightDraft = newValue
        }

        guard isAspectRatioLocked,
              let ratio = lockedAspectRatio ?? currentDraftAspectRatio,
              let editedValue = Double(newValue.trimmingCharacters(in: .whitespacesAndNewlines)),
              editedValue.isFinite,
              editedValue > 0
        else {
            return
        }

        switch editedDimension {
        case .width:
            guard let height = ratio.height(forWidth: editedValue) else { return }
            heightDraft = Self.draftText(for: height)
        case .height:
            guard let width = ratio.width(forHeight: editedValue) else { return }
            widthDraft = Self.draftText(for: width)
        }
    }

    /// 論理名（日本語）: ページキャンバスアスペクト比ロック切替関数
    /// 処理概要: W/H の連動状態を切り替え、有効化時は現在の入力値から固定比率を取得します。
    private func toggleAspectRatioLock() {
        isAspectRatioLocked.toggle()
        guard isAspectRatioLocked else { return }
        lockedAspectRatio = currentDraftAspectRatio ?? PageCanvasAspectRatio(width: page.canvas.width, height: page.canvas.height)
    }

    /// 論理名（日本語）: ページキャンバス入力確定関数
    /// 処理概要: 必須入力と数値条件を満たす場合だけキャンバス配置を適用します。
    private func commitIfValid() {
        guard let parsedInput,
              let parsedHTMLDocumentContext
        else {
            return
        }
        onCommit(
            parsedInput.x,
            parsedInput.y,
            parsedInput.width,
            parsedInput.height,
            parsedInput.name,
            parsedInput.previewContext,
            parsedHTMLDocumentContext
        )
    }

    /// 論理名（日本語）: ページキャンバスdraftリセット関数
    /// 処理概要: Store 側で更新されたキャンバス値を入力欄へ反映します。
    ///
    /// - Parameter canvas: 入力欄へ反映するキャンバス定義。
    private func resetDrafts(with canvas: OpenGraphiteCanvas) {
        nameDraft = canvas.displayName ?? ""
        xDraft = Self.draftText(for: canvas.x)
        yDraft = Self.draftText(for: canvas.y)
        widthDraft = Self.draftText(for: canvas.width)
        heightDraft = Self.draftText(for: canvas.height)
        mockFieldDrafts = Self.mockFieldDrafts(
            for: canvas.previewContext.fieldMocks,
            injectableFieldNames: Self.injectableMockFieldNames(
                langSource: langSourceDraft,
                langField: langFieldDraft,
                dirSource: dirSourceDraft,
                dirField: dirFieldDraft,
                i18nLocaleField: i18nInspection?.localeField,
                fieldMocks: canvas.previewContext.fieldMocks
            )
        )
        if isAspectRatioLocked {
            lockedAspectRatio = PageCanvasAspectRatio(width: canvas.width, height: canvas.height)
        }
    }

    /// 論理名（日本語）: HTML Document draftリセット関数
    /// 処理概要: Store 側で更新された HTML document context を入力欄へ反映します。
    ///
    /// - Parameter context: 入力欄へ反映する HTML document context。
    private func resetHTMLDocumentDrafts(with context: OpenGraphiteHTMLDocumentContext) {
        langSourceDraft = context.langSource
        langValueDraft = context.langValue
        langFieldDraft = context.langField
        dirSourceDraft = context.dirSource
        dirValueDraft = context.dirValue
        dirFieldDraft = context.dirField
        mockFieldDrafts = Self.mockFieldDrafts(
            for: page.canvas.previewContext.fieldMocks,
            injectableFieldNames: Self.injectableMockFieldNames(
                langSource: context.langSource,
                langField: context.langField,
                dirSource: context.dirSource,
                dirField: context.dirField,
                i18nLocaleField: i18nInspection?.localeField,
                fieldMocks: page.canvas.previewContext.fieldMocks
            ),
            preserving: mockFieldDrafts
        )
    }

    /// 論理名（日本語）: Mock State draft同期関数
    /// 処理概要: HTML Document の binding metadata と保存済み Mock State から注入可能フィールド行を再構成します。
    private func synchronizeMockFieldDrafts() {
        mockFieldDrafts = Self.mockFieldDrafts(
            for: page.canvas.previewContext.fieldMocks,
            injectableFieldNames: currentInjectableMockFieldNames,
            preserving: mockFieldDrafts
        )
    }

    /// 論理名（日本語）: ページキャンバスdraft検証関数
    /// 処理概要: 単一入力欄が必須・数値・正値条件を満たさない場合に invalid と判定します。
    ///
    /// - Parameters:
    ///   - draft: 検証する入力文字列。
    ///   - requiresPositive: 0 より大きい値が必要か。
    /// - Returns: 入力が不正な場合は `true`。
    private func isInvalidDraft(_ draft: String, requiresPositive: Bool = false) -> Bool {
        let value = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !value.isEmpty,
              let number = Double(value),
              number.isFinite
        else {
            return true
        }
        return requiresPositive && number <= 0
    }

    /// 論理名（日本語）: ページキャンバスdraft文字列生成関数
    /// 処理概要: 数値の編集しやすさを優先し、整数値は小数点なしで表示します。
    ///
    /// - Parameter value: 入力欄に表示する数値。
    /// - Returns: 入力欄向けの文字列。
    private static func draftText(for value: Double) -> String {
        let roundedValue = value.rounded()
        if abs(value - roundedValue) < 0.0001 {
            return String(Int(roundedValue))
        }
        return String(value)
    }

    /// 論理名（日本語）: 注入可能Mock Stateフィールド名生成関数
    /// 処理概要: HTML Document binding field と保存済み Mock State key から Inspector に表示する field 名を生成します。
    ///
    /// - Parameters:
    ///   - langSource: HTML Lang の source mode。
    ///   - langField: HTML Lang binding の field 名。
    ///   - dirSource: Text Dir の source mode。
    ///   - dirField: Text Dir binding の field 名。
    ///   - i18nLocaleField: 実装 runtime が言語解決に使う field 名。
    ///   - fieldMocks: `.ogp` に保存済みの runtime mock state 辞書。
    /// - Returns: 重複と空白名を除いた field 名。
    private static func injectableMockFieldNames(
        langSource: OpenGraphiteHTMLLangSource,
        langField: String,
        dirSource: OpenGraphiteHTMLDirSource,
        dirField: String,
        i18nLocaleField: String?,
        fieldMocks: [String: String]
    ) -> [String] {
        var names: [String] = []

        func appendUnique(_ rawName: String) {
            let name = rawName.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !name.isEmpty, !names.contains(name) else { return }
            names.append(name)
        }

        if langSource == .binding {
            appendUnique(langField)
        }
        if dirSource == .binding {
            appendUnique(dirField)
        }
        if let i18nLocaleField {
            appendUnique(i18nLocaleField)
        }
        for name in fieldMocks.keys.sorted() {
            appendUnique(name)
        }

        return names
    }

    /// 論理名（日本語）: mock state draft生成関数
    /// 処理概要: 注入可能 field 名と runtime mock state 辞書を Inspector の行 draft へ変換します。
    ///
    /// - Parameter fieldMocks: runtime mock state 辞書。
    /// - Parameter injectableFieldNames: Inspector に表示する注入可能 field 名。
    /// - Parameter currentDrafts: 編集中の値と ON/OFF を保持したい既存行。
    /// - Returns: 入力欄向けの行 draft。
    private static func mockFieldDrafts(
        for fieldMocks: [String: String],
        injectableFieldNames: [String],
        preserving currentDrafts: [PreviewMockFieldDraft] = []
    ) -> [PreviewMockFieldDraft] {
        let preservedDrafts = currentDrafts.reduce(into: [String: PreviewMockFieldDraft]()) { result, draft in
            let name = draft.name.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !name.isEmpty, result[name] == nil else { return }
            var normalizedDraft = draft
            normalizedDraft.name = name
            result[name] = normalizedDraft
        }

        return injectableFieldNames.compactMap { rawName in
            let name = rawName.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !name.isEmpty else { return nil }
            if let preservedDraft = preservedDrafts[name] {
                return preservedDraft
            }
            if let savedValue = fieldMocks[name] {
                return PreviewMockFieldDraft(name: name, value: savedValue, isOverrideEnabled: true)
            }
            return PreviewMockFieldDraft(name: name, value: "", isOverrideEnabled: false)
        }
    }
}

/// 論理名（日本語）: Locale別フォント行
/// 概要: Page Inspectorに表示する標準`font-family`のdefaultまたは`:lang()`宣言行を表します。
///
/// プロパティ:
/// - `id`: SwiftUI の行識別子。
/// - `locale`: defaultでは`nil`、locale overrideでは正規化済みBCP 47 tag。
/// - `title`: 表示名。
/// - `selector`: authored selectorまたは新規保存先selector。
/// - `value`: authored `font-family`値。
private struct LocaleTypographyFontEntry: Identifiable, Equatable {
    var id: String { locale ?? "default" }
    var locale: String?
    var title: String
    var selector: String
    var value: String
}

/// 論理名（日本語）: Locale別タイポグラフィセクション
/// 概要: page / component rootの標準`font-family`と任意BCP 47 `:lang()` ruleを編集します。
///
/// プロパティ:
/// - `typography`: Shared coreがCSS sourceから抽出したroot selectorとlocale宣言。
/// - `htmlDocumentContext`: HTML 正本の `<html>` attribute と binding metadata。
/// - `previewContext`: Page canvas の preview mock state。
/// - `i18nInspection`: 実装資源から検出した i18n runtime 設定。
/// - `onCommit`: defaultまたはlocale別`font-family`を保存する処理。
/// - `onSelectCandidate`: フォント候補と必要なstylesheetを保存する処理。
private struct LocaleTypographyFontSection: View {
    var typography: OpenGraphiteLocaleTypographyListResult?
    var htmlDocumentContext: OpenGraphiteHTMLDocumentContext
    var previewContext: OpenGraphitePreviewContext
    var i18nInspection: OpenGraphiteI18nRuntimeInspection?
    var onCommit: (String?, String) -> Void
    var onSelectCandidate: (String?, OpenGraphiteFontCandidate) -> Void

    @State private var localeDraft = ""
    @State private var additionalLocales: [String] = []

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let activeLocaleLabel {
                InspectorInfoRow(label: "Active", value: activeLocaleLabel)
            }

            ForEach(entries) { entry in
                VStack(alignment: .leading, spacing: 8) {
                    HStack(alignment: .firstTextBaseline, spacing: 8) {
                        Text(entry.title)
                            .font(.caption.weight(.semibold))
                            .lineLimit(1)
                        Spacer(minLength: 0)
                        Text(entry.selector)
                            .font(.caption2.monospaced())
                            .foregroundStyle(.secondary)
                            .lineLimit(1)
                            .minimumScaleFactor(0.72)
                    }

                    CSSFontFamilyVariableField(
                        key: "font-family",
                        value: entry.value
                    ) { value in
                        onCommit(entry.locale, value)
                    } onSelectCandidate: { candidate in
                        onSelectCandidate(entry.locale, candidate)
                    }
                }
                .padding(8)
                .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                .overlay(
                    RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                        .stroke(EditorColumnStyle.separatorColor.opacity(0.7), lineWidth: 1)
                )
            }

            HStack(spacing: 8) {
                TextField("BCP 47 locale", text: $localeDraft)
                    .textFieldStyle(.roundedBorder)
                    .font(.caption.monospaced())
                    .onSubmit(addLocaleIfValid)

                Button(action: addLocaleIfValid) {
                    Image(systemName: "plus")
                        .font(.caption.weight(.semibold))
                        .frame(width: 22, height: 22)
                }
                .buttonStyle(.plain)
                .disabled(normalizedLocaleDraft == nil)
                .help("Add :lang() font rule")
            }

            if localeDraftIsInvalid {
                Text("Enter a valid BCP 47 language tag.")
                    .font(.caption2)
                    .foregroundStyle(.red)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var entries: [LocaleTypographyFontEntry] {
        let defaultDeclaration = preferredDeclaration(for: "default")
        var result = [LocaleTypographyFontEntry(
            locale: nil,
            title: "Default",
            selector: defaultDeclaration?.selector ?? rootSelector,
            value: defaultDeclaration?.value ?? ""
        )]
        var seenLocales = Set<String>()

        for locale in localeCandidates {
            guard !seenLocales.contains(locale), let entry = entry(forLocale: locale) else { continue }
            result.append(entry)
            seenLocales.insert(locale)
        }

        return result
    }

    private var localeCandidates: [String] {
        var locales: [String] = []

        func appendLocale(_ value: String?) {
            guard let normalized = Self.normalizedLocale(value),
                  !locales.contains(where: { $0.caseInsensitiveCompare(normalized) == .orderedSame })
            else {
                return
            }
            locales.append(normalized)
        }

        for declaration in typography?.declarations ?? [] where declaration.locale != "default" {
            appendLocale(declaration.locale)
        }
        appendLocale(htmlDocumentContext.langValue)
        if htmlDocumentContext.langSource == .binding {
            appendLocale(previewContext.fieldMocks[htmlDocumentContext.langField])
        }
        if let localeField = i18nInspection?.localeField {
            appendLocale(previewContext.fieldMocks[localeField])
        }
        appendLocale(i18nInspection?.lng.value)
        appendLocale(i18nInspection?.fallbackLng.value)
        for resource in i18nInspection?.resources ?? [] {
            appendLocale(resource.locale)
        }
        for locale in additionalLocales {
            appendLocale(locale)
        }

        return locales
    }

    private var rootSelector: String {
        let value = typography?.rootSelector.trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        return value.isEmpty ? ":root" : value
    }

    private var normalizedLocaleDraft: String? {
        Self.normalizedLocale(localeDraft)
    }

    private var localeDraftIsInvalid: Bool {
        !localeDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty && normalizedLocaleDraft == nil
    }

    private var activeLocaleLabel: String? {
        if htmlDocumentContext.langSource == .binding,
           let normalized = Self.normalizedLocale(previewContext.fieldMocks[htmlDocumentContext.langField]) {
            return normalized
        }
        return Self.normalizedLocale(htmlDocumentContext.langValue)
            ?? i18nInspection?.localeField.flatMap { Self.normalizedLocale(previewContext.fieldMocks[$0]) }
    }

    /// 論理名（日本語）: Localeフォント行生成関数
    /// 処理概要: localeを既存authored selectorまたはroot-scoped標準`:lang()` selectorの表示行へ変換します。
    ///
    /// - Parameter locale: locale 名。
    /// - Returns: 表示行。locale 名が不正な場合は `nil`。
    private func entry(forLocale locale: String) -> LocaleTypographyFontEntry? {
        guard let normalized = Self.normalizedLocale(locale) else { return nil }
        let declaration = preferredDeclaration(for: normalized)
        let parsedLocale = OpenGraphiteLocaleTypographyLocale.parse(normalized)
        return LocaleTypographyFontEntry(
            locale: normalized,
            title: Self.localizedLocaleName(for: normalized),
            selector: declaration?.selector ?? parsedLocale?.selector(rootSelector: rootSelector) ?? rootSelector,
            value: declaration?.value ?? ""
        )
    }

    /// 論理名（日本語）: Locale宣言優先解決関数
    /// 処理概要: 同じlocaleの重複宣言から`!important`とsource orderに従う表示対象を選びます。
    ///
    /// - Parameter locale: `default`または正規化済みBCP 47 tag。
    /// - Returns: Inspectorで編集するauthored宣言。未設定時は`nil`。
    private func preferredDeclaration(for locale: String) -> OpenGraphiteLocaleTypographyDeclaration? {
        (typography?.declarations ?? [])
            .filter { $0.locale.caseInsensitiveCompare(locale) == .orderedSame }
            .max { lhs, rhs in
                if lhs.important != rhs.important { return !lhs.important && rhs.important }
                return lhs.sourceOrder < rhs.sourceOrder
            }
    }

    /// 論理名（日本語）: Locale追加関数
    /// 処理概要: Sharedと同じBCP 47 parserで正規化できたlocaleを、固定allowlistなしで編集行へ追加します。
    private func addLocaleIfValid() {
        guard let locale = normalizedLocaleDraft else { return }
        if !additionalLocales.contains(where: { $0.caseInsensitiveCompare(locale) == .orderedSame }) {
            additionalLocales.append(locale)
        }
        localeDraft = ""
    }

    /// 論理名（日本語）: Locale名正規化関数
    /// 処理概要: Sharedのselector-safe parserを使い、任意BCP 47 tagをcanonical casingへ正規化します。
    ///
    /// - Parameter locale: 入力 locale 名。
    /// - Returns: 正規化済み locale。空または不正な場合は `nil`。
    private static func normalizedLocale(_ locale: String?) -> String? {
        guard case let .locale(identifier)? = OpenGraphiteLocaleTypographyLocale.parse(locale) else { return nil }
        return identifier
    }

    /// 論理名（日本語）: Locale表示名生成関数
    /// 処理概要: システムの locale 表示名を使い、取得できない場合は token を表示します。
    ///
    /// - Parameter locale: 正規化済み locale token。
    /// - Returns: Inspector 表示用 locale 名。
    private static func localizedLocaleName(for locale: String) -> String {
        if let name = Locale.current.localizedString(forIdentifier: locale), !name.isEmpty {
            return "\(name) (\(locale))"
        }
        return locale
    }
}

/// 論理名（日本語）: Project資源インスペクター
/// 概要: Project セグメントで選択した実装資源と依存性の詳細を表示・編集します。
///
/// プロパティ:
/// - `resource`: 選択中の Project 資源。
/// - `loadedProject`: 読み込み済み `.ogp`。
/// - `inspection`: i18n runtime 検査結果。
/// - `migrationStatus`: 明示Web contract migrationの確認・適用状態。
/// - `onRecommendI18n`: 推奨 runtime / locale JSON を実装資源へ作成する処理。
/// - `onUpdateI18nRuntime`: literal i18n runtime 設定を実装資源へ保存する処理。
/// - `onPreviewMigration`: sourceを変更しないProject migration dry-runを開始する処理。
private struct ProjectResourceInspectorView: View {
    var resource: OpenGraphiteProjectResourceSelection
    var loadedProject: LoadedOpenGraphiteProject?
    var designTokens: [OpenGraphiteDesignToken]
    var i18nInspection: OpenGraphiteI18nRuntimeInspection?
    var migrationStatus: OpenGraphiteProjectMigrationStatus
    var onUpdateDesignToken: (_ name: String, _ value: String) -> Void
    var onRemoveDesignToken: (_ name: String) -> Void
    var onRecommendI18n: () -> Void
    var onUpdateI18nRuntime: (_ loadPath: String?, _ fallbackLocale: String?) -> Void
    var onPreviewMigration: () -> Void

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 14) {
                ProjectResourceSummaryPanel(resource: resource)

                switch resource {
                case .overview:
                    projectOverview
                case .htmlRoot:
                    pathResourceSection(title: "HTML Root", path: htmlRootPath)
                case .cssLibrary:
                    pathResourceSection(title: "CSS", path: loadedProject?.project.cssLibrary ?? "-")
                case .designTokens(let path):
                    InspectorSection(title: "Design Tokens", sectionID: .designTokens) {
                        DesignTokenEditorSection(
                            cssPath: path,
                            tokens: designTokens,
                            onUpdate: onUpdateDesignToken,
                            onRemove: onRemoveDesignToken
                        )
                    }
                case .runtime(let path):
                    pathResourceSection(title: "Runtime", path: path)
                case .iconCDN(let library, let provider, let package, let version, let usedCount, let iconNames):
                    iconCDNResourceSection(
                        library: library,
                        provider: provider,
                        package: package,
                        version: version,
                        usedCount: usedCount,
                        iconNames: iconNames
                    )
                case .i18nRuntime:
                    InspectorSection(title: "I18n Runtime", sectionID: .i18nRuntime) {
                        I18nRuntimeEditorSection(
                            inspection: i18nInspection,
                            onRecommend: onRecommendI18n,
                            onCommit: onUpdateI18nRuntime
                        )
                    }
                case .localeResource(let locale, let path):
                    InspectorSection(title: "Locale Resource", sectionID: .localeResource) {
                        LocaleResourceInspectorSection(
                            locale: locale,
                            path: path,
                            status: localeStatus(locale: locale, path: path),
                            onCreate: onRecommendI18n
                        )
                    }
                }
            }
            .padding(.horizontal, 12)
            .padding(.vertical, 12)
            .frame(maxWidth: .infinity, alignment: .topLeading)
        }
        .frame(maxWidth: .infinity)
    }

    @ViewBuilder
    private var projectOverview: some View {
        InspectorSection(title: "Project", sectionID: .project) {
            InspectorInfoRow(label: "name", value: loadedProject?.project.name ?? "-")
            InspectorInfoRow(label: "manifest", value: loadedProject?.fileURL.lastPathComponent ?? "-")
            InspectorInfoRow(label: "repository", value: loadedProject?.rootURL.path ?? "-")
            InspectorInfoRow(label: "html root", value: loadedProject?.project.htmlRoot ?? "-")
            InspectorInfoRow(label: "css", value: loadedProject?.project.cssLibrary ?? "-")
        }

        InspectorSection(title: "I18n Runtime", sectionID: .i18nRuntime) {
            I18nRuntimeSummaryContent(inspection: i18nInspection)
        }

        InspectorSection(title: "Web Contract Migration", sectionID: .projectMigration) {
            InspectorInfoRow(label: "policy", value: "Explicit only")
            InspectorInfoRow(label: "status", value: migrationStatus.label)
            InspectorInfoRow(label: "target", value: migrationStatus.targetVersion ?? "-")
            Text(migrationStatus.detail)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .fixedSize(horizontal: false, vertical: true)

            Button(action: onPreviewMigration) {
                HStack(spacing: 6) {
                    Image(systemName: "doc.text.magnifyingglass")
                    Text("Preview Migration…")
                    Spacer()
                }
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 9)
                .padding(.vertical, 7)
                .frame(maxWidth: .infinity)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                .overlay(
                    RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                        .stroke(Color.accentColor.opacity(0.24), lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
            .disabled(loadedProject == nil)
            .help("Sourceを変更せずmigration差分を確認")
        }
    }

    @ViewBuilder
    private func iconCDNResourceSection(
        library: String,
        provider: String,
        package: String,
        version: String,
        usedCount: Int,
        iconNames: [String]
    ) -> some View {
        InspectorSection(title: "Icon CDN", sectionID: .iconCDN) {
            InspectorInfoRow(label: "Library", value: library)
            InspectorInfoRow(label: "Provider", value: provider)
            InspectorInfoRow(label: "Package", value: package)
            InspectorInfoRow(label: "Version", value: version.isEmpty ? "-" : version)
            InspectorInfoRow(label: "Status", value: version.lowercased() == "latest" ? "Unpinned" : "External")
            InspectorInfoRow(label: "Used Count", value: "\(usedCount)")
            InspectorInfoRow(label: "Icons", value: iconNames.isEmpty ? "-" : iconNames.joined(separator: ", "))
        }
    }

    @ViewBuilder
    private func pathResourceSection(title: String, path: String) -> some View {
        InspectorSection(title: title, sectionID: .resourcePath) {
            InspectorInfoRow(label: "path", value: path)
            InspectorInfoRow(label: "status", value: resolvedURL(for: path).map { FileManager.default.fileExists(atPath: $0.path) ? "Found" : "Missing" } ?? "-")
            if let url = resolvedURL(for: path) {
                InspectorInfoRow(label: "resolved", value: url.path)
            }
        }
    }

    private var htmlRootPath: String {
        loadedProject?.project.htmlRoot ?? "-"
    }

    private func resolvedURL(for path: String) -> URL? {
        guard let loadedProject, !path.isEmpty, path != "-" else { return nil }
        if path.hasPrefix("/") {
            return URL(fileURLWithPath: path)
        }
        return loadedProject.rootURL.appendingPathComponent(path).standardizedFileURL
    }

    private func localeStatus(locale: String, path: String) -> OpenGraphiteI18nResourceStatus {
        if let resource = i18nInspection?.resources.first(where: { $0.locale == locale }) {
            return resource
        }
        return OpenGraphiteI18nResourceStatus(
            locale: locale,
            path: path,
            exists: FileManager.default.fileExists(atPath: path),
            editable: true
        )
    }
}

/// 論理名（日本語）: デザイントークン編集セクション
/// 概要: Project CSS の `:root` に保存された CSS custom property を一覧・追加・削除できる Inspector セクションです。
///
/// プロパティ:
/// - `cssPath`: token を保存する CSS file path。
/// - `tokens`: 表示する design token 一覧。
/// - `onUpdate`: token 保存時に呼び出す処理。
/// - `onRemove`: token 削除時に呼び出す処理。
private struct DesignTokenEditorSection: View {
    var cssPath: String
    var tokens: [OpenGraphiteDesignToken]
    var onUpdate: (_ name: String, _ value: String) -> Void
    var onRemove: (_ name: String) -> Void

    @State private var newTokenName = ""
    @State private var newTokenValue = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            InspectorInfoRow(label: "path", value: cssPath)
            InspectorInfoRow(label: "count", value: "\(tokens.count)")

            if tokens.isEmpty {
                Text("No tokens")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 7)
                    .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
            } else {
                VStack(alignment: .leading, spacing: 8) {
                    ForEach(tokens) { token in
                        DesignTokenRow(
                            token: token,
                            onUpdate: onUpdate,
                            onRemove: onRemove
                        )
                    }
                }
            }

            VStack(alignment: .leading, spacing: 7) {
                Text("New Token")
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)

                InspectorInputChrome(
                    icon: InspectorParameterIcon.attribute("token"),
                    iconHelp: "Token"
                ) {
                    TextField("--color-primary", text: $newTokenName)
                        .textFieldStyle(.plain)
                        .font(.caption.monospaced())
                        .onSubmit(addTokenIfValid)
                        .frame(minWidth: 0, maxWidth: .infinity)
                }

                InspectorInputChrome(
                    icon: InspectorParameterIcon.cssVariable(newTokenName.isEmpty ? "--token" : newTokenName),
                    iconHelp: "Value"
                ) {
                    TextField("#2563eb", text: $newTokenValue)
                        .textFieldStyle(.plain)
                        .font(.caption.monospaced())
                        .onSubmit(addTokenIfValid)
                        .frame(minWidth: 0, maxWidth: .infinity)
                }

                Button(action: addTokenIfValid) {
                    HStack(spacing: 6) {
                        Image(systemName: "plus")
                        Text("Add")
                    }
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 7)
                    .foregroundStyle(canAddToken ? Color.white : Color.secondary)
                    .background(
                        RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                            .fill(canAddToken ? Color.accentColor : EditorColumnStyle.elevatedRowFill)
                    )
                }
                .buttonStyle(.plain)
                .disabled(!canAddToken)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private var canAddToken: Bool {
        Self.isValidTokenName(newTokenName)
            && !newTokenValue.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty
    }

    /// 論理名（日本語）: デザイントークン追加関数
    /// 処理概要: 入力中の token 名と値を正規化し、保存後に draft を初期化します。
    private func addTokenIfValid() {
        guard canAddToken else { return }
        let name = newTokenName.trimmingCharacters(in: .whitespacesAndNewlines)
        let value = newTokenValue.trimmingCharacters(in: .whitespacesAndNewlines)
        onUpdate(name, value)
        newTokenName = ""
        newTokenValue = ""
    }

    /// 論理名（日本語）: デザイントークン名UI判定関数
    /// 処理概要: core 側と同じ ASCII 範囲の CSS custom property 名だけを追加ボタン有効条件にします。
    private static func isValidTokenName(_ name: String) -> Bool {
        let normalizedName = name.trimmingCharacters(in: .whitespacesAndNewlines)
        return normalizedName.range(
            of: #"^--[A-Za-z_][A-Za-z0-9_-]*$"#,
            options: [.regularExpression]
        ) != nil
    }
}

/// 論理名（日本語）: デザイントークン行
/// 概要: 既存 design token の値、参照文字列、削除操作を表示します。
///
/// プロパティ:
/// - `token`: 表示対象 token。
/// - `onUpdate`: 値更新時に呼び出す処理。
/// - `onRemove`: 削除時に呼び出す処理。
private struct DesignTokenRow: View {
    var token: OpenGraphiteDesignToken
    var onUpdate: (_ name: String, _ value: String) -> Void
    var onRemove: (_ name: String) -> Void

    @State private var draftValue: String
    @FocusState private var isFocused: Bool

    /// 論理名（日本語）: デザイントークン行初期化関数
    /// 処理概要: token の現在値を draft として保持します。
    ///
    /// - Parameters:
    ///   - token: 表示対象 token。
    ///   - onUpdate: 値更新時に呼び出す処理。
    ///   - onRemove: 削除時に呼び出す処理。
    init(
        token: OpenGraphiteDesignToken,
        onUpdate: @escaping (_ name: String, _ value: String) -> Void,
        onRemove: @escaping (_ name: String) -> Void
    ) {
        self.token = token
        self.onUpdate = onUpdate
        self.onRemove = onRemove
        _draftValue = State(initialValue: token.value)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 7) {
            HStack(spacing: 8) {
                VStack(alignment: .leading, spacing: 2) {
                    Text(token.name)
                        .font(.caption.monospaced().weight(.semibold))
                        .lineLimit(1)
                        .truncationMode(.middle)
                    Text(token.category)
                        .font(.caption2)
                        .foregroundStyle(.secondary)
                        .lineLimit(1)
                }

                Spacer(minLength: 0)

                Button(action: copyReference) {
                    OpenGraphiteIconView(icon: .parameterLink, size: 13)
                        .frame(width: 26, height: 24)
                }
                .buttonStyle(.plain)
                .help(token.reference)

                Button {
                    onRemove(token.name)
                } label: {
                    Image(systemName: "trash")
                        .font(.caption.weight(.semibold))
                        .frame(width: 26, height: 24)
                }
                .buttonStyle(.plain)
                .foregroundStyle(.secondary)
                .help("Remove")
            }

            InspectorInputChrome(
                icon: InspectorParameterIcon.cssVariable(token.name),
                iconHelp: token.name
            ) {
                TextField("", text: $draftValue)
                    .textFieldStyle(.plain)
                    .font(.caption.monospaced())
                    .focused($isFocused)
                    .onSubmit(commitIfChanged)
                    .frame(minWidth: 0, maxWidth: .infinity)
            }

            Text(token.reference)
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .truncationMode(.middle)
        }
        .padding(8)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
        .onChange(of: token.value) { _, newValue in
            draftValue = newValue
        }
        .onChange(of: isFocused) { _, isFocused in
            guard !isFocused else { return }
            commitIfChanged()
        }
    }

    /// 論理名（日本語）: デザイントークン値確定関数
    /// 処理概要: draft 値を trim し、変更がある場合だけ Project CSS へ保存します。
    private func commitIfChanged() {
        let nextValue = draftValue.trimmingCharacters(in: .whitespacesAndNewlines)
        draftValue = nextValue
        guard nextValue != token.value.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        onUpdate(token.name, nextValue)
    }

    /// 論理名（日本語）: デザイントークン参照コピー関数
    /// 処理概要: `var(--token)` 形式の参照文字列を pasteboard へ保存します。
    private func copyReference() {
        let pasteboard = NSPasteboard.general
        pasteboard.clearContents()
        pasteboard.setString(token.reference, forType: .string)
    }
}

/// 論理名（日本語）: Project資源概要パネル
/// 概要: Project Inspector 上部に選択中実装資源の種類と補助情報を表示します。
///
/// プロパティ:
/// - `resource`: 選択中の Project 資源。
private struct ProjectResourceSummaryPanel: View {
    var resource: OpenGraphiteProjectResourceSelection

    var body: some View {
        HStack(spacing: 10) {
            OpenGraphiteIconView(icon: icon, size: 17)
                .frame(width: 28, height: 28)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.accentFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))

            VStack(alignment: .leading, spacing: 2) {
                Text(resource.title)
                    .font(.headline)
                    .lineLimit(1)
                Text(resource.detail)
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }
            Spacer(minLength: 0)
        }
        .padding(10)
        .background(EditorColumnStyle.rowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
    }

    private var icon: OpenGraphiteIcon {
        switch resource {
        case .overview:
            return .projectPanel
        case .i18nRuntime:
            return .i18nResource
        case .localeResource:
            return .localeResource
        case .designTokens:
            return .designTokenResource
        case .iconCDN:
            return .iconCDNResource
        case .htmlRoot, .cssLibrary, .runtime:
            return .dependencyResource
        }
    }
}

/// 論理名（日本語）: Page用i18n runtime概要セクション
/// 概要: Page Inspector で共有 i18n runtime の検出状態を read-only で表示し、Project 依存性へ移動します。
///
/// プロパティ:
/// - `inspection`: i18n runtime 検査結果。
/// - `onOpenProjectResource`: Project セグメントの i18n runtime へ移動する処理。
private struct I18nRuntimeSummarySection: View {
    var inspection: OpenGraphiteI18nRuntimeInspection?
    var onOpenProjectResource: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            I18nRuntimeSummaryContent(inspection: inspection)

            Button(action: onOpenProjectResource) {
                HStack(spacing: 6) {
                    Image(systemName: "arrow.right.square")
                    Text("Open Project Dependency")
                    Spacer()
                }
                .font(.caption.weight(.semibold))
                .padding(.horizontal, 9)
                .padding(.vertical, 7)
                .frame(maxWidth: .infinity)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                .overlay(
                    RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                        .stroke(Color.accentColor.opacity(0.24), lineWidth: 1)
                )
            }
            .buttonStyle(.plain)
        }
    }
}

/// 論理名（日本語）: i18n runtime概要内容
/// 概要: Project / Page 双方で使う i18n runtime の read-only 検出情報を表示します。
///
/// プロパティ:
/// - `inspection`: i18n runtime 検査結果。
private struct I18nRuntimeSummaryContent: View {
    var inspection: OpenGraphiteI18nRuntimeInspection?

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            if let inspection {
                InspectorInfoRow(label: "Adapter", value: adapterLabel(inspection.adapter))
                InspectorInfoRow(label: "Config Source", value: shortPath(inspection.configSource))
                InspectorInfoRow(label: "Load Path", value: propertyLabel(inspection.loadPath))
                InspectorInfoRow(label: "Fallback Locale", value: propertyLabel(inspection.fallbackLng))
                InspectorInfoRow(label: "Locale Field", value: inspection.localeField ?? "-")

                I18nResourceStatusList(resources: inspection.resources)
            } else {
                Text("Not detected")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private func adapterLabel(_ adapter: OpenGraphiteI18nAdapter) -> String {
        switch adapter {
        case .i18next:
            return "i18next"
        case .unknown:
            return "unknown"
        }
    }

    private func propertyLabel(_ property: OpenGraphiteI18nConfigProperty) -> String {
        switch property.source {
        case .literal:
            return "\(property.value ?? "-") · Project"
        case .external:
            return "\(property.expression ?? "External") · Read only"
        case .missing:
            return "-"
        }
    }

    private func shortPath(_ path: String?) -> String {
        guard let path, !path.isEmpty else { return "-" }
        return URL(fileURLWithPath: path).lastPathComponent
    }
}

/// 論理名（日本語）: i18n runtime編集セクション
/// 概要: Project Inspector で literal な i18n runtime 設定を編集します。
///
/// プロパティ:
/// - `inspection`: i18n runtime 検査結果。
/// - `onRecommend`: 推奨 runtime / locale JSON を実装資源へ作成する処理。
/// - `onCommit`: literal 設定を実装資源へ保存する処理。
private struct I18nRuntimeEditorSection: View {
    var inspection: OpenGraphiteI18nRuntimeInspection?
    var onRecommend: () -> Void
    var onCommit: (_ loadPath: String?, _ fallbackLocale: String?) -> Void
    @State private var loadPathDraft = ""
    @State private var fallbackLocaleDraft = ""

    var body: some View {
        VStack(alignment: .leading, spacing: 10) {
            if let inspection {
                InspectorInfoRow(label: "Adapter", value: adapterLabel(inspection.adapter))
                InspectorInfoRow(label: "Config Source", value: shortPath(inspection.configSource))
                InspectorInfoRow(label: "Locale Field", value: inspection.localeField ?? "-")

                I18nRuntimeLiteralField(
                    label: "Load Path",
                    value: $loadPathDraft,
                    placeholder: "/locales/{{lng}}.json",
                    isEditable: inspection.loadPath.source == .literal,
                    readOnlyValue: propertyLabel(inspection.loadPath),
                    isInvalid: loadPathDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    onSubmit: commitIfValid
                )

                I18nRuntimeLiteralField(
                    label: "Fallback Locale",
                    value: $fallbackLocaleDraft,
                    placeholder: "ja",
                    isEditable: inspection.fallbackLng.source == .literal,
                    readOnlyValue: propertyLabel(inspection.fallbackLng),
                    isInvalid: fallbackLocaleDraft.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    onSubmit: commitIfValid
                )

                I18nResourceStatusList(resources: inspection.resources)

                HStack(spacing: 8) {
                    Button(action: commitIfValid) {
                        Text("Apply")
                            .font(.caption.weight(.semibold))
                            .frame(maxWidth: .infinity)
                            .padding(.vertical, 7)
                            .foregroundStyle(canCommit ? Color.white : Color.secondary)
                            .background(
                                RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                                    .fill(canCommit ? Color.accentColor : EditorColumnStyle.elevatedRowFill)
                            )
                    }
                    .buttonStyle(.plain)
                    .disabled(!canCommit)

                    Button(action: onRecommend) {
                        Image(systemName: "wand.and.stars")
                            .font(.caption.weight(.semibold))
                            .frame(width: 32, height: 28)
                            .foregroundStyle(Color.accentColor)
                            .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                    }
                    .buttonStyle(.plain)
                    .help("Use recommended locale JSON")
                }
            } else {
                Text("Not detected")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
                Button(action: onRecommend) {
                    HStack(spacing: 6) {
                        Image(systemName: "wand.and.stars")
                        Text("Use recommended locale JSON")
                    }
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 7)
                    .foregroundStyle(Color.accentColor)
                    .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                }
                .buttonStyle(.plain)
            }
        }
        .frame(maxWidth: .infinity)
        .onAppear(perform: resetDrafts)
        .onChange(of: inspection) { _, _ in
            resetDrafts()
        }
    }

    private var canCommit: Bool {
        guard let inspection else { return false }
        let loadPath = loadPathDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        let fallbackLocale = fallbackLocaleDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        let canEditLoadPath = inspection.loadPath.source == .literal && !loadPath.isEmpty
        let canEditFallback = inspection.fallbackLng.source == .literal && !fallbackLocale.isEmpty
        let loadPathChanged = canEditLoadPath && loadPath != (inspection.loadPath.value ?? "")
        let fallbackChanged = canEditFallback && fallbackLocale != (inspection.fallbackLng.value ?? "")
        return loadPathChanged || fallbackChanged
    }

    private func commitIfValid() {
        guard let inspection, canCommit else { return }
        let loadPath = loadPathDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        let fallbackLocale = fallbackLocaleDraft.trimmingCharacters(in: .whitespacesAndNewlines)
        onCommit(
            inspection.loadPath.source == .literal && loadPath != (inspection.loadPath.value ?? "") ? loadPath : nil,
            inspection.fallbackLng.source == .literal && fallbackLocale != (inspection.fallbackLng.value ?? "") ? fallbackLocale : nil
        )
    }

    private func resetDrafts() {
        loadPathDraft = inspection?.loadPath.value ?? ""
        fallbackLocaleDraft = inspection?.fallbackLng.value ?? ""
    }

    private func adapterLabel(_ adapter: OpenGraphiteI18nAdapter) -> String {
        switch adapter {
        case .i18next:
            return "i18next"
        case .unknown:
            return "unknown"
        }
    }

    private func propertyLabel(_ property: OpenGraphiteI18nConfigProperty) -> String {
        switch property.source {
        case .literal:
            return property.value ?? "-"
        case .external:
            return property.expression ?? "External"
        case .missing:
            return "-"
        }
    }

    private func shortPath(_ path: String?) -> String {
        guard let path, !path.isEmpty else { return "-" }
        return URL(fileURLWithPath: path).lastPathComponent
    }
}

/// 論理名（日本語）: i18n runtime literal入力欄
/// 概要: literal 設定は入力欄、external / missing 設定は read-only 表示として描画します。
///
/// プロパティ:
/// - `label`: 項目名。
/// - `value`: literal 編集値。
/// - `placeholder`: placeholder。
/// - `isEditable`: 入力可能か。
/// - `readOnlyValue`: read-only 時の表示値。
/// - `isInvalid`: invalid 表示を出すか。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct I18nRuntimeLiteralField: View {
    var label: String
    @Binding var value: String
    var placeholder: String
    var isEditable: Bool
    var readOnlyValue: String
    var isInvalid: Bool
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(label)
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)

            if isEditable {
                InspectorInputChrome(
                    icon: InspectorParameterIcon.attribute(label),
                    iconHelp: label,
                    strokeColor: isInvalid ? Color.red.opacity(0.65) : Color.clear
                ) {
                    TextField(placeholder, text: $value)
                        .textFieldStyle(.plain)
                        .font(.caption.monospaced())
                        .onSubmit(onSubmit)
                        .frame(minWidth: 0, maxWidth: .infinity)
                }
            } else {
                Text(readOnlyValue)
                    .font(.caption.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(2)
                    .frame(maxWidth: .infinity, alignment: .leading)
                    .padding(.horizontal, 8)
                    .padding(.vertical, 6)
                    .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: i18n resource状態一覧
/// 概要: locale JSON resource の存在有無と編集可否を表示します。
///
/// プロパティ:
/// - `resources`: locale JSON の状態一覧。
private struct I18nResourceStatusList: View {
    var resources: [OpenGraphiteI18nResourceStatus]

    var body: some View {
        VStack(alignment: .leading, spacing: 6) {
            Text("Resource Status")
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
            ForEach(resources, id: \.locale) { resource in
                HStack(spacing: 6) {
                    Text(resource.locale)
                        .font(.caption2.monospaced().weight(.semibold))
                        .foregroundStyle(.secondary)
                        .frame(width: 34, alignment: .leading)
                    Text(resource.exists ? "Found" : "Missing")
                        .font(.caption2.weight(.semibold))
                        .foregroundStyle(Color.secondary)
                    Spacer(minLength: 6)
                    Text(resource.editable ? "Editable" : "Read only")
                        .font(.caption2)
                        .foregroundStyle(Color.secondary)
                }
                .padding(.horizontal, 8)
                .padding(.vertical, 6)
                .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
            }
        }
    }
}

/// 論理名（日本語）: Locale resourceインスペクターセクション
/// 概要: Project 依存性で選択された locale JSON の状態を表示し、未作成時の作成導線を出します。
///
/// プロパティ:
/// - `locale`: locale 名。
/// - `path`: JSON resource path。
/// - `status`: resource 状態。
/// - `onCreate`: 推奨 locale JSON 作成処理。
private struct LocaleResourceInspectorSection: View {
    var locale: String
    var path: String
    var status: OpenGraphiteI18nResourceStatus
    var onCreate: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 9) {
            InspectorInfoRow(label: "Locale", value: locale)
            InspectorInfoRow(label: "Path", value: path)
            InspectorInfoRow(label: "Status", value: status.exists ? "Found" : "Missing")
            InspectorInfoRow(label: "Write", value: status.editable ? "Editable" : "Read only")
            InspectorInfoRow(label: "Keys", value: keyCountLabel)

            if !status.exists && status.editable {
                Button(action: onCreate) {
                    HStack(spacing: 6) {
                        Image(systemName: "wand.and.stars")
                        Text("Create Resource")
                    }
                    .font(.caption.weight(.semibold))
                    .frame(maxWidth: .infinity)
                    .padding(.vertical, 7)
                    .foregroundStyle(Color.accentColor)
                    .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
                }
                .buttonStyle(.plain)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private var keyCountLabel: String {
        guard status.exists,
              let data = try? Data(contentsOf: URL(fileURLWithPath: path)),
              let object = try? JSONSerialization.jsonObject(with: data) as? [String: Any]
        else {
            return "-"
        }
        return "\(object.count)"
    }
}

/// 論理名（日本語）: ページ概要パネル
/// 概要: Inspector 上部に選択ページの識別子、HTML 相対パス、解像度を表示します。
///
/// プロパティ:
/// - `page`: 表示対象のページ。
private struct PageSummaryPanel: View {
    var page: OpenGraphitePage

    var body: some View {
        HStack(spacing: 10) {
            Image(systemName: "doc.text")
                .font(.system(size: 16, weight: .semibold))
                .frame(width: 28, height: 28)
                .foregroundStyle(Color.accentColor)
                .background(EditorColumnStyle.accentFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))

            VStack(alignment: .leading, spacing: 2) {
                Text(page.id)
                    .font(.headline)
                    .lineLimit(1)
                Text("\(page.path) · \(page.canvas.resolutionLabel)")
                    .font(.caption)
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)
            }

            Spacer()
        }
        .padding(10)
        .frame(maxWidth: .infinity, alignment: .leading)
        .background(EditorColumnStyle.elevatedRowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.panelRadius)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
    }
}

/// 論理名（日本語）: 任意キャンバス名フィールド
/// 概要: Page canvas のフロー解決用配置名を入力する任意テキスト欄です。
///
/// プロパティ:
/// - `label`: 入力欄ラベル。
/// - `text`: 入力文字列 binding。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct OptionalCanvasNameField: View {
    var label: String
    @Binding var text: String
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 4) {
                Text(label)
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)

                Text("optional")
                    .font(.caption2)
                    .foregroundStyle(Color.secondary.opacity(0.72))
                    .lineLimit(1)
            }

            InspectorInputChrome(
                icon: InspectorParameterIcon.attribute(label),
                iconHelp: label
            ) {
                TextField("desktop", text: $text)
                    .textFieldStyle(.plain)
                    .font(.caption.monospaced())
                    .onSubmit(onSubmit)
                    .frame(minWidth: 0, maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: HTML Langエディター
/// 概要: `<html lang>` の source mode、fallback、binding field を編集します。
///
/// プロパティ:
/// - `source`: `lang` の解決方式。
/// - `value`: `lang` 属性へ保存する literal / fallback 値。
/// - `field`: binding 時に参照する runtime field 名。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct HTMLLangDocumentEditor: View {
    @Binding var source: OpenGraphiteHTMLLangSource
    @Binding var value: String
    @Binding var field: String
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("HTML Lang")
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)

            Picker("HTML Lang Source", selection: $source) {
                ForEach(OpenGraphiteHTMLLangSource.allCases, id: \.self) { item in
                    Text(label(for: item)).tag(item)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            PreviewContextTextField(
                label: source == .binding ? "Fallback" : "Value",
                text: $value,
                placeholder: "ja",
                isInvalid: false,
                onSubmit: onSubmit
            )

            if source == .binding {
                PreviewContextTextField(
                    label: "Field",
                    text: $field,
                    placeholder: "selectedLanguage",
                    isInvalid: field.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    onSubmit: onSubmit
                )
            }
        }
        .frame(maxWidth: .infinity)
    }

    private func label(for source: OpenGraphiteHTMLLangSource) -> String {
        switch source {
        case .literal:
            return "Literal"
        case .binding:
            return "Binding"
        }
    }
}

/// 論理名（日本語）: HTML Dirエディター
/// 概要: `<html dir>` の source mode、fallback、binding field を編集します。
///
/// プロパティ:
/// - `source`: `dir` の解決方式。
/// - `value`: `dir` 属性へ保存する literal / fallback 値。
/// - `field`: binding 時に参照する runtime field 名。
/// - `isInvalidValue`: fallback 値が HTML dir として不正か。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct HTMLDirDocumentEditor: View {
    @Binding var source: OpenGraphiteHTMLDirSource
    @Binding var value: String
    @Binding var field: String
    var isInvalidValue: Bool
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            Text("Text Dir")
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)

            Picker("Text Dir Source", selection: $source) {
                ForEach(OpenGraphiteHTMLDirSource.allCases, id: \.self) { item in
                    Text(label(for: item)).tag(item)
                }
            }
            .pickerStyle(.segmented)
            .labelsHidden()

            PreviewContextTextField(
                label: source == .literal ? "Value" : "Fallback",
                text: $value,
                placeholder: "ltr",
                isInvalid: isInvalidValue,
                onSubmit: onSubmit
            )

            if source == .binding {
                PreviewContextTextField(
                    label: "Field",
                    text: $field,
                    placeholder: "selectedDirection",
                    isInvalid: field.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty,
                    onSubmit: onSubmit
                )
            }
        }
        .frame(maxWidth: .infinity)
    }

    private func label(for source: OpenGraphiteHTMLDirSource) -> String {
        switch source {
        case .literal:
            return "Literal"
        case .auto:
            return "Auto"
        case .binding:
            return "Binding"
        }
    }
}

/// 論理名（日本語）: HTML Documentテキストフィールド
/// 概要: Page Inspector の HTML document context を編集する単一行入力欄です。
///
/// プロパティ:
/// - `label`: 入力欄ラベル。
/// - `text`: 入力文字列 binding。
/// - `placeholder`: 未入力時の表示例。
/// - `isInvalid`: 入力欄を invalid 表示にするか。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct PreviewContextTextField: View {
    var label: String
    @Binding var text: String
    var placeholder: String
    var isInvalid: Bool
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(label)
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)

            InspectorInputChrome(
                icon: InspectorParameterIcon.attribute(label),
                iconHelp: label,
                strokeColor: isInvalid ? Color.red.opacity(0.65) : Color.clear
            ) {
                TextField(placeholder, text: $text)
                    .textFieldStyle(.plain)
                    .font(.caption.monospaced())
                    .onSubmit(onSubmit)
                    .frame(minWidth: 0, maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: Mock Stateエディター
/// 概要: 注入可能な JavaScript runtime mock state field ごとの override 行を編集します。
///
/// プロパティ:
/// - `entries`: 編集中の注入可能 field override 行。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct PreviewMockStateEditor: View {
    @Binding var entries: [PreviewMockFieldDraft]
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            ForEach($entries) { $entry in
                PreviewMockStateRow(
                    entry: $entry,
                    onSubmit: onSubmit
                )
            }
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: Mock State行
/// 概要: 1 つの runtime parameter に対する override の ON/OFF と値を編集します。
///
/// プロパティ:
/// - `entry`: 編集中の override 行。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct PreviewMockStateRow: View {
    @Binding var entry: PreviewMockFieldDraft
    var onSubmit: () -> Void

    var body: some View {
        HStack(alignment: .bottom, spacing: 8) {
            Button(action: toggleOverride) {
                Image(systemName: entry.isOverrideEnabled ? "checkmark.circle.fill" : "circle")
                    .font(.system(size: 15, weight: .semibold))
                    .frame(width: 24, height: 28)
                    .foregroundStyle(entry.isOverrideEnabled ? Color.accentColor : Color.secondary)
            }
            .buttonStyle(.plain)
            .help(entry.isOverrideEnabled ? "Override を無効化" : "Override を有効化")
            .padding(.bottom, 1)

            VStack(alignment: .leading, spacing: 5) {
                Text(entry.name)
                    .font(.caption2.monospaced().weight(.semibold))
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .truncationMode(.middle)

                InspectorInputChrome(
                    icon: InspectorParameterIcon.parameterValue,
                    iconHelp: entry.name,
                    strokeColor: entry.isOverrideEnabled ? Color.clear : EditorColumnStyle.separatorColor.opacity(0.7)
                ) {
                    TextField("value", text: $entry.value)
                        .textFieldStyle(.plain)
                        .font(.caption.monospaced())
                        .onSubmit(onSubmit)
                        .frame(minWidth: 0, maxWidth: .infinity)
                }
                .opacity(entry.isOverrideEnabled ? 1 : 0.56)
            }
            .frame(maxWidth: .infinity)
        }
        .padding(.horizontal, 8)
        .padding(.vertical, 8)
        .background(EditorColumnStyle.rowFill, in: RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius))
        .overlay(
            RoundedRectangle(cornerRadius: EditorColumnStyle.rowRadius)
                .stroke(EditorColumnStyle.separatorColor.opacity(0.5), lineWidth: 1)
        )
    }

    /// 論理名（日本語）: Mock State override切替関数
    /// 処理概要: この parameter 行を preview へ注入するかどうかを切り替えます。
    private func toggleOverride() {
        entry.isOverrideEnabled.toggle()
    }
}

/// 論理名（日本語）: 必須キャンバス数値フィールド
/// 概要: ページキャンバス配置用の必須数値入力欄を表示します。
///
/// プロパティ:
/// - `label`: 入力欄ラベル。
/// - `text`: 入力文字列 binding。
/// - `isInvalid`: 入力欄を invalid 表示にするか。
/// - `showsRelationship`: 他入力欄と連動していることを示す枠線を表示するか。
/// - `onSubmit`: Enter 確定時に実行する処理。
private struct RequiredCanvasNumberField: View {
    var label: String
    @Binding var text: String
    var isInvalid: Bool
    var showsRelationship: Bool = false
    var onSubmit: () -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 4) {
                Text(label)
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)

                Text("required")
                    .font(.caption2)
                    .foregroundStyle(Color.secondary.opacity(0.72))
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)
            }

            InspectorInputChrome(
                icon: InspectorParameterIcon.canvasMetric(label),
                iconHelp: label,
                strokeColor: fieldStrokeColor,
                scrub: InspectorInputScrubConfiguration(
                    profile: InspectorScrubProfile(step: 1, fallbackUnit: "", allowsNegative: true),
                    currentValue: { text },
                    onScrub: { nextValue in text = nextValue },
                    onCommit: onSubmit
                )
            ) {
                TextField("", text: $text)
                    .textFieldStyle(.plain)
                    .font(.caption.monospaced())
                    .onSubmit(onSubmit)
                    .frame(minWidth: 0, maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity)
    }

    private var fieldStrokeColor: Color {
        if isInvalid {
            return Color.red.opacity(0.65)
        }
        if showsRelationship {
            return Color.accentColor.opacity(0.54)
        }
        return Color.clear
    }
}

/// 論理名（日本語）: インスペクター空状態ビュー
/// 概要: ノード未選択時に右カラムの新しい軽量スタイルで選択案内を表示します。
private struct InspectorEmptyStateView: View {
    var body: some View {
        VStack(spacing: 8) {
            Text("No Selection")
                .font(.title3.weight(.semibold))
                .foregroundStyle(.secondary)

            Text("Pages / Components のカードまたは Canvas でページかノードを選択してください。")
                .font(.caption)
                .foregroundStyle(.secondary)
                .multilineTextAlignment(.center)
                .lineLimit(3)
                .padding(.horizontal, 28)
        }
    }
}

/// 論理名（日本語）: Inspector属性presence操作
/// 概要: missing属性への空値追加とpresent属性tokenの削除を、値編集とは独立したaccessibility actionとして表します。
enum InspectorAttributePresenceAction: Equatable {
    case addEmpty
    case remove

    /// 論理名（日本語）: 属性presence操作初期化関数
    /// 処理概要: source上の属性token存在状態から追加または削除actionを選びます。
    ///
    /// - Parameter isPresent: 属性tokenが存在するか。
    init(isPresent: Bool) {
        self = isPresent ? .remove : .addEmpty
    }

    /// 論理名（日本語）: 属性presence操作アイコン名
    /// 処理概要: 空値属性追加または属性token削除を示す標準system image名を返します。
    var systemImageName: String {
        switch self {
        case .addEmpty: "plus.circle"
        case .remove: "minus.circle"
        }
    }

    /// 論理名（日本語）: 属性presenceアクセシビリティラベル生成関数
    /// 処理概要: VoiceOver向けに属性名と追加/削除intentを明示したラベルを返します。
    ///
    /// - Parameter attributeName: 対象属性名。
    /// - Returns: accessibility label。
    func accessibilityLabel(attributeName: String) -> String {
        switch self {
        case .addEmpty: "\(attributeName)属性を追加"
        case .remove: "\(attributeName)属性を削除"
        }
    }
}

/// 論理名（日本語）: 編集可能属性フィールド
/// 概要: standard `role` などの属性値をテキスト入力し、Enter またはフォーカスアウトで確定する入力行です。
///
/// プロパティ:
/// - `label`: 属性名。
/// - `value`: 現在値。
/// - `isPresent`: sourceに属性tokenが存在するか。`nil`ではpresence操作を表示しません。
/// - `onCommit`: 適用時に呼び出す処理。
/// - `onRemove`: 属性tokenを明示削除するときに呼び出す処理。
private struct EditableAttributeField: View {
    var label: String
    var value: String
    var isPresent: Bool?
    var onCommit: (String) -> Void
    var onRemove: (() -> Void)?

    @State private var draft: String
    @FocusState private var isFocused: Bool

    /// 論理名（日本語）: 編集可能属性フィールド初期化関数
    /// 処理概要: 現在値を draft state へコピーし、適用処理を保持します。
    ///
    /// - Parameters:
    ///   - label: 属性名。
    ///   - value: 現在値。
    ///   - isPresent: source上の属性token存在状態。
    ///   - onCommit: 適用時に呼び出す処理。
    ///   - onRemove: 属性tokenを削除する処理。
    init(
        label: String,
        value: String,
        isPresent: Bool? = nil,
        onCommit: @escaping (String) -> Void,
        onRemove: (() -> Void)? = nil
    ) {
        self.label = label
        self.value = value
        self.isPresent = isPresent
        self.onCommit = onCommit
        self.onRemove = onRemove
        _draft = State(initialValue: value)
    }

    var body: some View {
        HStack(spacing: 8) {
            Text(label)
                .font(.caption2)
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .minimumScaleFactor(0.7)
                .frame(minWidth: 60, idealWidth: 86, maxWidth: 96, alignment: .leading)

            InspectorInputChrome(
                icon: InspectorParameterIcon.attribute(label),
                iconHelp: label
            ) {
                TextField("", text: $draft)
                    .textFieldStyle(.plain)
                    .font(.caption.monospaced())
                    .focused($isFocused)
                    .onSubmit(commitIfChanged)
                    .frame(minWidth: 0, maxWidth: .infinity)
            }

            if let isPresent, let onRemove {
                let action = InspectorAttributePresenceAction(isPresent: isPresent)
                Button {
                    if action == .remove {
                        onRemove()
                    } else {
                        onCommit(draft)
                    }
                } label: {
                    Image(systemName: action.systemImageName)
                }
                .buttonStyle(.plain)
                .help(action == .remove ? "\(label)属性を削除" : "\(label)属性を空値で追加")
                .accessibilityLabel(action.accessibilityLabel(attributeName: label))
            }
        }
        .frame(maxWidth: .infinity)
        .onChange(of: value) { _, newValue in
            draft = newValue
        }
        .onChange(of: isFocused) { _, isFocused in
            guard !isFocused else { return }
            commitIfChanged()
        }
    }

    /// 論理名（日本語）: 編集可能属性変更時適用関数
    /// 処理概要: 標準属性の先頭末尾空白を保持し、表示値から変更された場合だけ属性更新を反映します。
    private func commitIfChanged() {
        guard draft != value else { return }
        onCommit(draft)
    }
}

/// 論理名（日本語）: ノード整列コントロール
/// 概要: 選択ノードの並び方向に合わせて、主軸・交差軸のアイコン選択をまとめて提示します。
///
/// プロパティ:
/// - `node`: 対象の OpenGraphite ノード。
/// - `onCommit`: CSS declaration をまとめて反映する処理。
private struct NodeAlignmentControls: View {
    var node: OpenGraphiteNode
    var onCommit: ([String: String]) -> Void

    var body: some View {
        VStack(alignment: .leading, spacing: 8) {
            InspectorAlignmentAxisStrip(
                title: isVerticalLayout ? "justify-content · 主軸 (縦)" : "justify-content · 主軸 (横)",
                options: InspectorAlignmentAxisOptions.mainAxisOptions(isVerticalLayout: isVerticalLayout),
                selectedValue: justifyContent,
                effectiveValue: InspectorAlignmentModel.resolvedJustifyContent(
                    justifyContent,
                    computedValue: node.computedStyle.justifyContent
                )
            ) { value in
                onCommit(["justify-content": value])
            }

            InspectorAlignmentAxisStrip(
                title: isVerticalLayout ? "align-items · 交差軸 (横)" : "align-items · 交差軸 (縦)",
                options: InspectorAlignmentAxisOptions.crossAxisOptions(isVerticalLayout: isVerticalLayout),
                selectedValue: alignItems,
                effectiveValue: InspectorAlignmentModel.resolvedAlignItems(
                    alignItems,
                    computedValue: node.computedStyle.alignItems
                )
            ) { value in
                onCommit(["align-items": value])
            }

            if !InspectorAlignmentModel.supportsAlignment(layout) {
                Text("現在の computed display では flex / grid 整列は描画へ反映されません。")
                    .font(.caption2)
                    .foregroundStyle(.secondary)
                    .fixedSize(horizontal: false, vertical: true)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
    }

    private var layout: String {
        node.layout ?? ""
    }

    private var isVerticalLayout: Bool {
        InspectorAlignmentModel.isVerticalLayout(layout)
    }

    private var alignItems: String {
        node.cssVariables["align-items"] ?? ""
    }

    private var justifyContent: String {
        node.cssVariables["justify-content"] ?? ""
    }
}
/// 論理名（日本語）: インスペクターフィールドグリッド
/// 概要: CSS declaration 入力欄を Inspector 幅に応じて一列から複数列へ畳む汎用コンテナです。
///
/// プロパティ:
/// - `content`: グリッド内に表示する SwiftUI content。
private struct InspectorFieldGrid<Content: View>: View {
    @ViewBuilder var content: Content

    private let columns = [
        GridItem(.adaptive(minimum: InspectorLayoutMetrics.fieldGridMinimumWidth), spacing: 8)
    ]

    var body: some View {
        LazyVGrid(columns: columns, alignment: .leading, spacing: 8) {
            content
        }
        .frame(maxWidth: .infinity)
    }
}

/// 論理名（日本語）: CSS宣言フィールド
/// 概要: CSS property または OpenGraphite 予約 custom property のキーと値入力欄を表示し、Enter またはフォーカスアウトで確定します。
///
/// プロパティ:
/// - `key`: CSS property または OpenGraphite 予約 custom property 名。
/// - `value`: 現在値。
/// - `onCommit`: 適用時に呼び出す処理。
private struct CSSVariableField: View {
    var key: String
    var value: String
    var onCommit: (String) -> Void

    @State private var draft: String
    @FocusState private var isFocused: Bool

    /// 論理名（日本語）: CSS宣言フィールド初期化関数
    /// 処理概要: 現在値を draft state へコピーし、適用処理を保持します。
    ///
    /// - Parameters:
    ///   - key: CSS property または OpenGraphite 予約 custom property 名。
    ///   - value: 現在値。
    ///   - onCommit: 適用時に呼び出す処理。
    init(key: String, value: String, onCommit: @escaping (String) -> Void) {
        self.key = key
        self.value = value
        self.onCommit = onCommit
        _draft = State(initialValue: value)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            Text(key)
                .font(.caption2.monospaced())
                .foregroundStyle(.secondary)
                .lineLimit(1)
                .minimumScaleFactor(0.72)

            HStack(spacing: 6) {
                InspectorInputChrome(
                    icon: InspectorParameterIcon.cssVariable(key),
                    iconHelp: key
                ) {
                    TextField("", text: $draft)
                        .textFieldStyle(.plain)
                        .font(.caption.monospaced())
                        .focused($isFocused)
                        .onSubmit(commitIfChanged)
                        .frame(minWidth: 0, maxWidth: .infinity)
                }
                .frame(minWidth: 0, maxWidth: .infinity)
            }
        }
        .frame(maxWidth: .infinity)
        .onChange(of: value) { _, newValue in
            draft = newValue
        }
        .onChange(of: isFocused) { _, isFocused in
            guard !isFocused else { return }
            commitIfChanged()
        }
    }

    /// 論理名（日本語）: CSS宣言変更時適用関数
    /// 処理概要: 入力値を trim し、変更がある場合だけ CSS declaration 更新を反映します。
    private func commitIfChanged() {
        let nextValue = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        draft = nextValue
        guard nextValue != value.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        onCommit(nextValue)
    }
}

/// 論理名（日本語）: CSS色宣言フィールド
/// 概要: `background` などの色系 CSS declaration をスウォッチ、ColorPicker、CSS 文字列で編集します。
///
/// プロパティ:
/// - `key`: CSS property または OpenGraphite 予約 custom property 名。
/// - `value`: 現在値。
/// - `initialColor`: 現在値が CSS 色として解釈できないときの ColorPicker 初期色。
/// - `onCommit`: 色または CSS 文字列の適用時に呼び出す処理。
private struct CSSColorVariableField: View {
    var key: String
    var value: String
    var initialColor: Color
    var onCommit: (String) -> Void

    @State private var draft: String
    @State private var pickerColor: Color
    @FocusState private var isFocused: Bool

    /// 論理名（日本語）: CSS色宣言フィールド初期化関数
    /// 処理概要: 現在値を draft state へコピーし、ColorPicker の初期色を決定します。
    ///
    /// - Parameters:
    ///   - key: CSS property または OpenGraphite 予約 custom property 名。
    ///   - value: 現在値。
    ///   - initialColor: CSS 色として解釈できない場合に使う初期色。
    ///   - onCommit: 適用時に呼び出す処理。
    init(key: String, value: String, initialColor: Color, onCommit: @escaping (String) -> Void) {
        self.key = key
        self.value = value
        self.initialColor = initialColor
        self.onCommit = onCommit
        _draft = State(initialValue: value)
        _pickerColor = State(initialValue: CSSColorValue(cssString: value)?.color ?? initialColor)
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 5) {
            HStack(spacing: 6) {
                Text(key)
                    .font(.caption2.monospaced())
                    .foregroundStyle(.secondary)
                    .lineLimit(1)
                    .minimumScaleFactor(0.72)

                Spacer()

                CSSColorSwatch(colorValue: parsedDraft)
            }

            if isEditable {
                HStack(spacing: 6) {
                    CSSColorPickerPreview(
                        text: $draft,
                        pickerColor: $pickerColor,
                        initialColor: initialColor,
                        onPick: commitPickedColor
                    )

                    InspectorInputChrome(
                        icon: InspectorParameterIcon.cssVariable(key),
                        iconHelp: key
                    ) {
                        TextField("", text: $draft)
                            .textFieldStyle(.plain)
                            .font(.caption.monospaced())
                            .focused($isFocused)
                            .onSubmit(commitDraftIfChanged)
                            .frame(minWidth: 0, maxWidth: .infinity)
                    }
                    .frame(minWidth: 0, maxWidth: .infinity)
                }
            } else {
                CSSUnsupportedValueNotice(value: value)
            }
        }
        .frame(maxWidth: .infinity, alignment: .leading)
        .onChange(of: value) { _, newValue in
            draft = newValue
            pickerColor = CSSColorValue(cssString: newValue)?.color ?? initialColor
        }
        .onChange(of: isFocused) { _, isFocused in
            guard !isFocused else { return }
            commitDraftIfChanged()
        }
    }

    private var parsedDraft: CSSColorValue? {
        CSSColorValue(cssString: draft)
    }

    private var isEditable: Bool {
        let normalizedValue = value.trimmingCharacters(in: .whitespacesAndNewlines)
        return normalizedValue.isEmpty || CSSColorValue(cssString: normalizedValue) != nil
    }

    /// 論理名（日本語）: 色選択変更時適用関数
    /// 処理概要: ColorPicker が生成した CSS 色文字列を変更がある場合だけ反映します。
    private func commitPickedColor(_ nextValue: String) {
        guard nextValue != value.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        onCommit(nextValue)
    }

    /// 論理名（日本語）: draft変更時適用関数
    /// 処理概要: テキスト入力中の CSS 色文字列を確定し、有効な値か未設定なら変更時だけ反映します。
    private func commitDraftIfChanged() {
        let normalizedValue = draft.trimmingCharacters(in: .whitespacesAndNewlines)
        guard normalizedValue.isEmpty || CSSColorValue(cssString: normalizedValue) != nil else { return }
        draft = normalizedValue
        guard normalizedValue != value.trimmingCharacters(in: .whitespacesAndNewlines) else { return }
        if let cssColor = CSSColorValue(cssString: normalizedValue) {
            pickerColor = cssColor.color
        }
        onCommit(normalizedValue)
    }
}

/// 論理名（日本語）: CSS色スウォッチ
/// 概要: CSS 色として解釈できる値を小さなプレビューとして表示します。
///
/// プロパティ:
/// - `colorValue`: 表示対象の CSS 色値。nil の場合は未解析状態を示します。
private struct CSSColorSwatch: View {
    var colorValue: CSSColorValue?

    var body: some View {
        ZStack {
            RoundedRectangle(cornerRadius: 5)
                .fill(EditorColumnStyle.elevatedRowFill)

            if let colorValue {
                RoundedRectangle(cornerRadius: 5)
                    .fill(colorValue.color)
            } else {
                Image(systemName: "slash.circle")
                    .font(.caption2.weight(.semibold))
                    .foregroundStyle(.secondary)
            }
        }
        .frame(width: 24, height: 20)
        .overlay(
            RoundedRectangle(cornerRadius: 5)
                .stroke(EditorColumnStyle.separatorColor, lineWidth: 1)
        )
        .help(colorValue?.cssHexString ?? "CSS色として解析できない値")
    }
}
