// Desktop integration harness. Compiled into a separate exe, never into the
// application. It drives the shipped UI through the same controls as the user.
#include "Editor.hpp"
#include <iostream>
#include <fstream>

namespace og {
namespace {
std::string read(const fs::path& path) {
    std::ifstream file(path, std::ios::binary);
    if (!file) throw std::runtime_error("テストファイルがありません。 " + utf8(path.native()));
    return std::string(std::istreambuf_iterator<char>(file), std::istreambuf_iterator<char>());
}
struct Step {
    Role role;
    std::string name, condition, action;
    std::function<void()> verify;
};

const std::string helpers = R"JS(
const find = (selector, root = document) => {
  const target = root.querySelector(selector);
  if (target) return target;
  for (const host of root.querySelectorAll("*")) {
    if (!host.shadowRoot) continue;
    const child = find(selector, host.shadowRoot);
    if (child) return child;
  }
};
const get = id => find('#' + id);
const click = id => get(id).click();
const change = (id, value) => {
  get(id).value = value;
  get(id).dispatchEvent(new Event("change", {bubbles: true}));
};
const canvasColor = () => getComputedStyle(document.documentElement).getPropertyValue("--canvas").trim();
const css = () => getComputedStyle(get('engine-picker')).gap;
const input = () => find('input[data-property=gap]');
const dimensions = () => find('[data-dimensions]')?.textContent || '';
const ready = document.body?.dataset.ready === 'true';
)JS";

void requireValue(bool ok, const std::string& reason) {
    if (!ok) throw std::runtime_error(reason);
}

void testBridge(const fs::path& folder) {
    const auto config = Json{{"resources", utf8(folder.native())}, {"system", "WebView2"}, {"version", OG_VERSION}}.dump();
    const auto handle = og_new(reinterpret_cast<const uint8_t*>(config.data()), config.size());
    requireValue(handle != nullptr, "og_new returned null");
    const auto invalid = og_call(handle, nullptr, 0);
    const auto error = Json::parse(invalid.bytes, invalid.bytes + invalid.len);
    og_free(invalid);
    requireValue(error["ok"] == false, "Malformed request did not fail");
    const std::string home = R"({"op":"home"})";
    const auto valid = og_call(handle, reinterpret_cast<const uint8_t*>(home.data()), home.size());
    const auto result = Json::parse(valid.bytes, valid.bytes + valid.len);
    og_free(valid);
    og_drop(handle);
    requireValue(result["ok"] == true && result["data"]["system"] == "WebView2", "og_call");
}
} // namespace

class Integration {
    std::deque<Step> steps;
    bool busy = false;
    bool ready = false;
    ULONGLONG start{};
    fs::path folder, design, css;
    std::string original, html, manifest, pose;
    Editor editor;
    Json observation;
    void expectSource(bool edited) {
        const auto bundled = read(folder / L"Examples/AppUI/public/_components/engine-picker.css");
        requireValue(original == bundled, "Application design was modified");
        auto expected = original;
        if (edited) expected.replace(original.find("gap: 4px"), 8, "gap: 8px");
        requireValue(read(css) == expected, "Unexpected CSS edit");
        requireValue(read(design / L"OpenGraphiteUI.ogp") == manifest, "Unexpected placement edit");
        requireValue(read(design / L"public/_components/engine-picker.html") == html, "Unexpected HTML edit");
    }
    void prepare(bool packs) {
        auto add = [&](Role role, std::string name, std::string when, std::string action = "", Action check = {}) {
            steps.push_back({role, name, when, action, std::move(check)});
        };
        // コンディション：空の利用者領域でヘルプから原稿を開く（Given）
        add(Role::Panel, "ready", "ready", "", [this] { editor.event("command", "design"); });
        add(Role::Panel, "design", "!get('editor').hidden && find('[data-node]')", "click('components')", [this] {
            manifest = read(design / L"OpenGraphiteUI.ogp");
            html = read(design / L"public/_components/engine-picker.html");
            expectSource(false);
        });
        add(Role::Panel, "component", "find('[data-node=uienginepicker]')", "find('[data-node=uienginepicker]').click()");
        add(Role::Canvas, "system", "find('.sheet.active[data-engine=system] iframe') && find('.outline')", "",
            [this] { pose = observation.value("pose", ""); requireValue(!pose.empty(), "Missing transform"); });
        add(Role::Panel, "inspector", "dimensions() && input()?.value === '4px'");
        // 検証内容：同一配置で3方式を切り替え、余白を変更する（When）
        if (packs) {
            for (const std::string engine : {"webkit", "chromium", "system"}) {
                add(Role::Panel, engine + "-choose", "get('engine-picker').getAttribute('aria-busy') !== 'true'",
                    "click('engine-picker'); click('" + engine + "')");
                const auto content = engine == "system" ? "iframe')" : "img')?.naturalWidth > 0";
                add(Role::Canvas, engine + "-render", "find('.sheet.active[data-engine=" + engine +
                    "] " + content + " && find('.outline')", "", [this] {
                    requireValue(observation["pose"] == pose, "Transform changed on switch");
                });
                add(Role::Panel, engine + "-selected", "dimensions() && get('" + engine +
                    "').getAttribute('aria-checked') === 'true' && get('undo').disabled", "", [this] { expectSource(false); });
            }
        }
        add(Role::Panel, "build", "get('undo').disabled", "", [this] { editor.event("command", "check"); });
        add(Role::Check, "baseline", "ready && css() === '4px' && !window.OGHost");
        add(Role::Panel, "gap", "input()?.value === '4px'", R"JS(
            const field = input();
            field.focus();
            field.value = "8px";
            field.dispatchEvent(new Event("input", {bubbles:true}));
            field.dispatchEvent(new Event("change", {bubbles:true}));
            field.blur();
        )JS");
        // 期待値：確認用の画面だけが変わり、Undo と Redo で正本を再現できる（Then）
        add(Role::Check, "rebuilt", "ready && css() === '8px' && !window.OGHost",
            "click('settings'); change('language','en'); change('theme','dark'); click('back')");
        add(Role::Check, "dark", "document.documentElement.lang === 'en' && get('engine-label').textContent === 'System' && canvasColor() === '#121417'",
            "change('theme','light')");
        add(Role::Check, "light", "canvasColor() === '#e7eaef'", "click('engine-picker'); click('chromium')");
        add(Role::Check, "isolated", "get('engine-label')?.textContent === 'Chromium'");
        add(Role::Panel, "undo", "document.documentElement.lang === 'ja' && css() === '4px' && get('system').getAttribute('aria-checked') === 'true' && !get('undo').disabled && dimensions()",
            "click('undo')", [this] { expectSource(true); });
        add(Role::Check, "restored", "ready && css() === '4px'");
        add(Role::Panel, "redo", "get('undo').disabled && !get('redo').disabled", "click('redo')", [this] { expectSource(false); });
        add(Role::Check, "second-build", "ready && css() === '8px'");
        add(Role::Panel, "close", "!get('undo').disabled && dimensions()", "click('home')", [this] { expectSource(true); });
        add(Role::Panel, "reopen", "!get('welcome').hidden", "click('design')");
        add(Role::Panel, "no-overwrite", "!get('editor').hidden && get('undo').disabled && find('[data-node]')", "",
            [this] { expectSource(true); });
    }
    void fail(const std::string& why) {
        std::cerr << "FAILED " << (steps.empty() ? "" : steps.front().name) << ' ' << why << ' ' << observation.dump() << '\n';
        editor.quit(1);
    }
    void tick() {
        if (steps.empty()) { editor.quit(); return; }
        if (GetTickCount64() - start > 50000) { fail("Desktop session timeout"); return; }
        if (!ready || busy) return;
        const auto& step = steps.front();
        auto surface = step.role == Role::Panel ? editor.panel() : step.role == Role::Canvas ? editor.canvas() : editor.design();
        if (!surface) return;
        const std::string query = "(() => {" + helpers + "try { if (!(" + step.condition + R"JS()) {
            return {status:"waiting", message:get("status")?.textContent || get("message")?.textContent,
                error:get("welcome-error")?.textContent || get("inspector-error")?.textContent};
          }
          const state = {status:"ok", pose:get("world")?.style.transform, dimensions:dimensions(),
             engine:get("engine-picker")?.title, dpi:devicePixelRatio};
        )JS" + step.action + "; return state; } catch (e) { return {status:'error',message:e.message}; } })()";
        busy = true;
        surface->evaluate(wide(query), [this](Json result) {
            busy = false;
            if (!result.is_object()) return;
            observation = result;
            if (result.value("status", "") == "error") { fail(result.value("message", "")); return; }
            if (result.value("status", "") != "ok") return;
            auto& current = steps.front();
            try {
                if (current.verify) current.verify();
                observation["stage"] = current.name;
                observation["milliseconds"] = GetTickCount64() - start;
                std::cout << observation.dump() << std::endl;
                steps.pop_front();
                start = GetTickCount64();
            } catch (const std::exception& ex) { fail(ex.what()); }
        });
    }
public:
    explicit Integration(const fs::path& root)
        : folder(root), design(support() / "Examples" / OG_VERSION / "AppUI"),
          css(design / "public/_components/engine-picker.css"),
          original(read(folder / "Examples/AppUI/public/_components/engine-picker.css")), editor(folder) {}
    int run(bool packs) {
        requireValue(!fs::exists(design), "Use a fresh OPENGRAPHITE_STATE_HOME for tests");
        testBridge(folder);
        prepare(packs);
        start = GetTickCount64();
        editor.onReady = [this] { ready = true; };
        editor.onError = [this](const auto& error) { fail(error); };
        editor.onTick = [this] { tick(); };
        return editor.run(false);
    }
};
} // namespace og

int wmain(int argc, wchar_t** argv) {
    if (argc < 2 || !GetEnvironmentVariableW(L"OPENGRAPHITE_STATE_HOME", nullptr, 0)) return 2;
    try {
        og::initThread();
        int code = og::Integration(std::filesystem::absolute(argv[1])).run(argc > 2 && std::wstring(argv[2]) == L"--engines");
        CoUninitialize();
        return code;
    } catch (const std::exception& ex) {
        std::cerr << ex.what() << '\n';
        return 1;
    }
}
