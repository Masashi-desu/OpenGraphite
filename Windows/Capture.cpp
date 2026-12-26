// Companion process for ogkiln. No application bridge, file navigation,
// browser profile, debug port or external command line is exposed to the page.
#include "Native.hpp"
#include <cstdio>
#include <fcntl.h>
#include <io.h>
#include <iostream>
#include <iterator>

namespace og {
class Capture {
    static constexpr UINT_PTR tick = 1;
    static constexpr UINT_PTR deadline = 2;
    HWND window{};
    std::shared_ptr<Surface> view;
    ComPtr<Environment> environment;
    Json request, measurement, response;
    std::string version;
    bool busy = false;
    bool done = false;
    int width = 0, height = 0;

    static std::pair<int, int> size(const Json& src) {
        const auto w = std::ceil(src.at("width").get<double>());
        const auto h = std::ceil(src.at("height").get<double>());
        if (w < 1 || h < 1 || w > 32767 || h > 32767 || w*h > 33554432)
            throw std::runtime_error("指定した画像の寸法が大きすぎます。");
        return {int(w), int(h)};
    }
    void finish(Json result) {
        if (done) return;
        done = true;
        response = std::move(result);
        PostQuitMessage(0);
    }
    void fail(const std::string& error) { finish({{"error", error}}); }

    void screenshot(Json result) {
        if (!result.is_object()) { busy = false; return; }
        if (result.at("revision") != request.at("revision") ||
            result.at("viewport").at("width") != width || result.at("viewport").at("height") != height)
            throw std::runtime_error("プレビューの文書または寸法が一致しません。");
        KillTimer(window, tick);
        measurement = std::move(result);
        auto [w, h] = size(request.value("fullPage", false) ? measurement.at("size") : request);
        const Json clip = {{"x", 0}, {"y", 0}, {"width", w}, {"height", h}, {"scale", 1}};
        view->protocol(L"Page.captureScreenshot", {{"format", "png"}, {"fromSurface", true},
            {"clip", clip}, {"captureBeyondViewport", true}}, [this](Json png) {
                if (!png.contains("data") || !png.at("data").is_string())
                    throw std::runtime_error("WebView2 から PNG を取得できません。");
                Json actual = {{"engine", "system"}, {"name", "WebView2"}, {"version", version}};
                finish({{"measurement", measurement}, {"actual", actual}, {"image", std::move(png.at("data"))}});
            });
    }
    void poll() {
        if (busy || done) return;
        busy = true;
        auto selection = request.value("selection", Json::array());
        auto query = L"window.OGMeasure?.ready ? window.OGMeasure.snapshot(" + wide(selection.dump(-1, ' ', true)) + L") : null";
        view->evaluate(query, [this](Json result) { screenshot(std::move(result)); });
    }
    void open(Environment* env, const std::string& build) {
        environment = env;
        version = build;
        view = std::make_shared<Surface>(window, Role::Capture, fs::path{}, [this](const auto& message) { fail(message); });
        view->beforeLoad = [this] {
            view->setTheme(request.value("theme", ""));
            view->protocol(L"Emulation.setDeviceMetricsOverride",
                {{"width", width}, {"height", height}, {"deviceScaleFactor", 1}, {"mobile", false}},
                [this](Json) { view->navigate(); });
        };
        view->ready = [this] { SetTimer(window, tick, 35, nullptr); };
        view->start(env, wide(request.at("url")));
    }

public:
    ~Capture() {
        if (view) view->close();
        if (window) DestroyWindow(window);
    }
    Json run(Json input) {
        request = std::move(input);
        if (!request.at("revision").is_string() || request.at("revision").get_ref<const std::string&>().empty() ||
            !previewUrl(wide(request.at("url")), wide(request.at("revision"))))
            throw std::runtime_error("プレビュー URL の確認に失敗しました。");
        std::tie(width, height) = size(request);
        window = CreateWindowExW(WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW, L"STATIC", L"", WS_POPUP,
                                 0, 0, width, height, nullptr, nullptr, GetModuleHandleW(nullptr), nullptr);
        if (!window) throw std::runtime_error("撮影領域を作成できません。");
        SetTimer(window, deadline, 28500, nullptr);
        createEnvironment([this](auto env, auto build) { open(env, build); },
                          [this](const auto& error) { fail(error); });
        MSG msg{};
        while (GetMessageW(&msg, nullptr, 0, 0) > 0) {
            if (msg.hwnd == window && msg.message == WM_TIMER) {
                if (msg.wParam == deadline) fail("WebView2 の撮影がタイムアウトしました。");
                else if (msg.wParam == tick) poll();
            } else {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        return response;
    }
};
} // namespace og

int wmain() {
    using namespace og;
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
    Json result;
    try {
        initThread();
        result = Capture().run(Json::parse(std::cin));
        CoUninitialize();
    } catch (const std::exception& ex) {
        result = Json{{"error", ex.what()}};
    }
    std::cout << result.dump(-1, ' ', false, Json::error_handler_t::replace);
    return result.contains("error") ? 1 : 0;
}
