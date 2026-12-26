#include "Editor.hpp"
#include <algorithm>
#include <set>
#include <cstring>
#include <dwmapi.h>
#include <shobjidl.h>
#include <shellapi.h>

namespace og {
namespace {
int CALLBACK collectFont(const LOGFONTW* font, const TEXTMETRICW*, DWORD, LPARAM context) {
    auto& names = *reinterpret_cast<std::set<std::wstring>*>(context);
    if (font->lfFaceName[0] && font->lfFaceName[0] != L'@') names.emplace(font->lfFaceName);
    return 1;
}

Json systemFonts(HWND window) {
    std::set<std::wstring> names;
    LOGFONTW filter{};
    filter.lfCharSet = DEFAULT_CHARSET;
    if (HDC dc = GetDC(window)) {
        EnumFontFamiliesExW(dc, &filter, collectFont, reinterpret_cast<LPARAM>(&names), 0);
        ReleaseDC(window, dc);
    }
    auto fonts = Json::array();
    for (const auto& name : names) fonts.push_back(utf8(name));
    return fonts;
}

constexpr UINT dispatchMessage = WM_APP + 74;
constexpr wchar_t className[] = L"OpenGraphite.Document";
enum Command { NewProject = 200, Open, NewWindow, Sample, Exit, Undo, Redo, Settings, Refresh, Check, Design };

HMENU menuBar() {
    auto bar = CreateMenu();
    auto file = CreatePopupMenu();
    AppendMenuW(file, MF_STRING, NewProject, L"新しいプロジェクト\tCtrl+N");
    AppendMenuW(file, MF_STRING, Open, L"開く…\tCtrl+O");
    AppendMenuW(file, MF_STRING, NewWindow, L"新規ウィンドウ\tCtrl+Shift+N");
    AppendMenuW(file, MF_STRING, Sample, L"サンプルを開く\tCtrl+Shift+O");
    AppendMenuW(file, MF_SEPARATOR, 0, nullptr);
    AppendMenuW(file, MF_STRING, Exit, L"閉じる\tAlt+F4");
    auto edit = CreatePopupMenu();
    AppendMenuW(edit, MF_STRING, Undo, L"取り消す\tCtrl+Z");
    AppendMenuW(edit, MF_STRING, Redo, L"やり直す\tCtrl+Y");
    AppendMenuW(edit, MF_STRING, Settings, L"設定…\tCtrl+,");
    auto view = CreatePopupMenu();
    AppendMenuW(view, MF_STRING, Refresh, L"再読み込み\tF5");
    AppendMenuW(view, MF_STRING, Check, L"デザインのビルド結果を確認\tCtrl+Shift+B");
    auto help = CreatePopupMenu();
    AppendMenuW(help, MF_STRING, Design, L"OpenGraphite のデザインを開く");
    for (const auto& item : {std::pair{file, L"ファイル(&F)"}, {edit, L"編集(&E)"}, {view, L"表示(&V)"}, {help, L"ヘルプ(&H)"}})
        AppendMenuW(bar, MF_POPUP, reinterpret_cast<UINT_PTR>(item.first), item.second);
    return bar;
}

void copyText(HWND window, const std::wstring& text) {
    const auto bytes = (text.size() + 1) * sizeof(wchar_t);
    auto handle = GlobalAlloc(GMEM_MOVEABLE, bytes);
    auto data = handle ? GlobalLock(handle) : nullptr;
    if (!data) { if (handle) GlobalFree(handle); throw std::runtime_error("コピーに失敗しました。"); }
    std::memcpy(data, text.c_str(), bytes);
    GlobalUnlock(handle);
    if (OpenClipboard(window)) {
        const bool copied = EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, handle);
        CloseClipboard();
        if (copied) return;
    }
    GlobalFree(handle);
    throw std::runtime_error("クリップボードを開けません。");
}

fs::path chooseFile(HWND window, bool create) {
    ComPtr<IFileDialog> dialog;
    require(CoCreateInstance(create ? CLSID_FileSaveDialog : CLSID_FileOpenDialog, nullptr, CLSCTX_INPROC_SERVER,
        IID_IFileDialog, reinterpret_cast<void**>(dialog.GetAddressOf())), "FileDialog");
    FILEOPENDIALOGOPTIONS options{};
    require(dialog->GetOptions(&options), "FileDialog options");
    require(dialog->SetOptions(options | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST |
        FOS_NOCHANGEDIR | (create ? FOS_OVERWRITEPROMPT : FOS_FILEMUSTEXIST)), "FileDialog options");
    const COMDLG_FILTERSPEC types[] = {{L"OpenGraphite", L"*.ogp"}};
    dialog->SetFileTypes(1, types);
    dialog->SetDefaultExtension(L"ogp");
    if (create) dialog->SetFileName(L"OpenGraphiteProject.ogp");
    const HRESULT result = dialog->Show(window);
    if (result == HRESULT_FROM_WIN32(ERROR_CANCELLED)) return {};
    require(result, "FileDialog");
    ComPtr<IShellItem> item;
    require(dialog->GetResult(&item), "FileDialog selection");
    Text path;
    require(item->GetDisplayName(SIGDN_FILESYSPATH, &path.value), "FileDialog path");
    return path.str();
}

HWND region(HWND parent) {
    const auto hwnd = CreateWindowExW(0, L"STATIC", L"", WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS,
                                      0, 0, 1, 1, parent, nullptr, GetModuleHandleW(nullptr), nullptr);
    if (!hwnd) throw std::runtime_error("描画領域を作成できません。");
    return hwnd;
}

int pixels(double value, double scale) { return int(std::lround(std::clamp(value, -100000., 100000.) * scale)); }
} // namespace

Editor::Editor(fs::path dir, fs::path file) : resources(std::move(dir)), project(std::move(file)) {
    // Never pump a modal loop inside a WebView2 callback.
    fail = [this](const std::string& reason) { post([this, reason] { recover(reason); }); };
}
Editor::~Editor() {
    done = true;
    core.reset();
    for (auto& surface : {controls, board, check, pendingCheck}) if (surface) surface->close();
    if (IsWindow(checkWindow)) DestroyWindow(checkWindow);
    if (IsWindow(window)) DestroyWindow(window);
}
int Editor::run(bool visible) {
    shown = visible;
    WNDCLASSEXW c{};
    c.cbSize = sizeof(c);
    c.hInstance = GetModuleHandleW(nullptr);
    c.hIcon = LoadIconW(c.hInstance, MAKEINTRESOURCEW(1));
    c.hCursor = LoadCursorW(nullptr, IDC_ARROW);
    c.hbrBackground = GetSysColorBrush(COLOR_WINDOW);
    c.lpszClassName = className;
    c.lpfnWndProc = procedure;
    if (!RegisterClassExW(&c)) throw std::runtime_error("ウィンドウを登録できません。");
    RECT area{};
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &area, 0);
    scale = GetDpiForSystem() / 96.;
    const int width = std::min(pixels(1360, scale), int(area.right - area.left));
    const int height = std::min(pixels(880, scale), int(area.bottom - area.top));
    window = CreateWindowExW(0, className, L"OpenGraphite", WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT,
                             CW_USEDEFAULT, width, height, nullptr, menuBar(), c.hInstance, this);
    if (!window) throw std::runtime_error("ウィンドウを作成できません。");
    scale = GetDpiForWindow(window) / 96.;
    panelWindow = region(window);
    canvasWindow = region(window);
    ShowWindow(panelWindow, SW_SHOWNA);
    layout();
    if (shown) ShowWindow(window, SW_SHOWNORMAL);
    if (onTick) SetTimer(window, 1, 60, nullptr);
    createEnvironment([this](auto env, auto version) { initialized(env, version); }, fail);
    return runLoop();
}

void Editor::post(Action task) {
    std::lock_guard lock(gate);
    if (done || !window) return;
    tasks.push_back(std::move(task));
    PostMessageW(window, dispatchMessage, 0, 0);
}
void Editor::pump() {
    Action next;
    {
        std::lock_guard lock(gate);
        if (done || tasks.empty()) return;
        next = std::move(tasks.front());
        tasks.pop_front();
    }
    next();
}
void Editor::quit(int result) {
    if (!done.exchange(true)) PostQuitMessage(result);
}
LRESULT CALLBACK Editor::procedure(HWND target, UINT msg, WPARAM wParam, LPARAM lParam) {
    auto* self = reinterpret_cast<Editor*>(GetWindowLongPtrW(target, GWLP_USERDATA));
    if (msg == WM_NCCREATE) {
        self = static_cast<Editor*>(reinterpret_cast<CREATESTRUCTW*>(lParam)->lpCreateParams);
        SetWindowLongPtrW(target, GWLP_USERDATA, reinterpret_cast<LONG_PTR>(self));
    }
    try {
        if (self && !self->done) return self->dispatch(target, msg, wParam, lParam);
    } catch (const std::exception& ex) {
        if (self) self->fail(ex.what());
    }
    return DefWindowProcW(target, msg, wParam, lParam);
}
LRESULT Editor::dispatch(HWND target, UINT msg, WPARAM wParam, LPARAM lParam) {
    if (target == checkWindow) {
        if (msg == WM_CLOSE) { closeCheck(); return 0; }
        if (msg == WM_SIZE || msg == WM_MOVE) {
            double dpi = GetDpiForWindow(target) / 96.;
            if (check) check->resize(dpi);
            if (pendingCheck) pendingCheck->resize(dpi);
            return 0;
        }
    }
    if (msg == WM_DPICHANGED) {
        if (target == window) scale = HIWORD(wParam) / 96.;
        const auto& r = *reinterpret_cast<const RECT*>(lParam);
        SetWindowPos(target, nullptr, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE);
        return 0;
    }
    if (!window || target != window) return DefWindowProcW(target, msg, wParam, lParam);
    switch (msg) {
        case dispatchMessage: pump(); return 0;
        case WM_COMMAND: command(LOWORD(wParam)); return 0;
        case WM_TIMER: if (onTick) onTick(); return 0;
        case WM_CLOSE: quit(); return 0;
        case WM_GETMINMAXINFO: {
            auto* info = reinterpret_cast<MINMAXINFO*>(lParam);
            info->ptMinTrackSize = {pixels(680, scale), pixels(480, scale)};
            return 0;
        }
        case WM_SIZE:
        case WM_MOVE: layout(); return 0;
    }
    return DefWindowProcW(target, msg, wParam, lParam);
}


void Editor::initialized(Environment* env, const std::string& version) {
    environment = env;
    core = std::make_unique<Core>(resources, version, [this](Action task) { post(std::move(task)); });
    setupControls();
}

void Editor::setupControls() {
    controls = std::make_shared<Surface>(panelWindow, Role::Panel, resources / L"Client", fail);
    controls->message = [this](const Json& data) { post([this, data] { handle(data); }); };
    controls->shortcut = [this](int key, bool shift) { shortcut(key, shift); };
    controls->ready = [this] {
        if (!project.empty()) {
            core->submit({{"op", "open"}, {"path", utf8(project.native())}},
                [this](Json reply) { event("opened", reply.dump()); });
            project.clear();
        }
        if (onReady) onReady();
    };
    controls->start(environment.Get(), L"index.html");
}
void Editor::event(const std::string& name, const Json& value) {
    if (controls) controls->send({{"event", name}, {"data", value}});
}

std::shared_ptr<Surface> Editor::ensureCanvas() {
    if (board) return board;
    board = std::make_shared<Surface>(canvasWindow, Role::Canvas, resources / L"Client", fail);
    board->message = [this](const Json& packet) {
        const auto& request = packet.at("request");
        if (request.value("op", "") == "host.notify" && request.contains("data") && request["data"].is_object()) {
            post([this, data = request["data"]] { event("canvas", data); });
        }
    };
    board->shortcut = [this](int key, bool shift) { shortcut(key, shift); };
    board->ready = [this] { if (board) board->setTheme(theme); };
    board->show(IsWindowVisible(canvasWindow) || !shown);
    board->start(environment.Get(), L"canvas.html");
    return board;
}
void Editor::resetCanvas() {
    if (board) board->close();
    board.reset();
    frame = nullptr;
    ShowWindow(canvasWindow, SW_HIDE);
}
void Editor::closeCheck() {
    if (!pendingCheck && !check) return;
    ShowWindow(checkWindow, SW_HIDE);
    if (pendingCheck) pendingCheck->close();
    pendingCheck.reset();
    if (check) check->close();
    check.reset();
    core->submit({{"op", "closeUI"}}, [](Json) {});
    event("checkClosed", nullptr);
}
void Editor::openCheck(const fs::path& index) {
    if (!checkWindow) {
        checkWindow = CreateWindowExW(0, className, L"OpenGraphite · デザインの確認",
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, CW_USEDEFAULT, CW_USEDEFAULT, pixels(1180, scale),
            pixels(740, scale), window, nullptr, GetModuleHandleW(nullptr), this);
        if (!checkWindow) throw std::runtime_error("確認画面を開けません。");
    }
    if (pendingCheck) pendingCheck->close();
    pendingCheck = std::make_shared<Surface>(checkWindow, Role::Check, index.parent_path(),
        [this](const auto& reason) { post([this, reason] { event("error", reason); }); });
    pendingCheck->show(false);
    pendingCheck->ready = [this, index, candidate = std::weak_ptr<Surface>(pendingCheck)] {
        post([this, index, candidate] {
            if (!pendingCheck || pendingCheck != candidate.lock()) return;
            if (check) check->close();
            check = std::move(pendingCheck);
            check->setTheme(theme);
            check->show(true);
            core->submit({{"op", "showUI"}, {"file", utf8(index.native())}}, [](Json) {});
            if (shown) ShowWindow(checkWindow, SW_SHOWNOACTIVATE);
        });
    };
    pendingCheck->start(environment.Get(), index.filename().wstring());
}

void Editor::layout() {
    if (!panelWindow || IsIconic(window)) return;
    RECT rect{};
    GetClientRect(window, &rect);
    SetWindowPos(panelWindow, HWND_BOTTOM, 0, 0, rect.right, rect.bottom, SWP_NOACTIVATE);
    if (controls) controls->resize(scale);
    placeCanvas();
}
void Editor::placeCanvas() {
    RECT area{};
    GetClientRect(window, &area);
    if (frame.is_object() && frame.value("visible", false)) {
        auto physical = [this](const char* key) { return pixels(frame.at(key).get<double>(), scale); };
        int x = std::max(0, physical("x")), y = std::max(0, physical("y"));
        int w = std::min(physical("width"), int(area.right) - x);
        int h = std::min(physical("height"), int(area.bottom) - y);
        if (w > 0 && h > 0) {
            SetWindowPos(canvasWindow, HWND_TOP, x, y, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            HRGN mask = nullptr;
            if (frame.contains("exclude") && frame["exclude"].is_object()) {
                const auto& r = frame["exclude"];
                mask = CreateRectRgn(0, 0, w, h);
                const auto diameter = std::max(1, pixels(r.value("radius", 0.) * 2, scale));
                auto hole = CreateRoundRectRgn(pixels(r.at("x"), scale), pixels(r.at("y"), scale),
                                                pixels(r.at("right"), scale) + 1, pixels(r.at("bottom"), scale) + 1,
                                                diameter, diameter);
                CombineRgn(mask, mask, hole, RGN_DIFF);
                DeleteObject(hole);
            }
            if (!SetWindowRgn(canvasWindow, mask, TRUE) && mask) DeleteObject(mask);
            auto view = ensureCanvas();
            view->resize(scale);
            view->show(true);
            return;
        }
    }
    if (board) board->show(false);
    ShowWindow(canvasWindow, SW_HIDE);
}

void Editor::handle(Json packet) {
    const auto id = packet.at("id").get<uint64_t>();
    auto reply = [weak = std::weak_ptr<Surface>(controls), id](Json result) {
        if (auto target = weak.lock(); target && id)
            target->send({{"id", id}, {"reply", std::move(result)}});
    };
    try {
        auto& request = packet.at("request");
        const auto op = request.at("op").get<std::string>();
        if (op == "host.frame") {
            frame = request;
            placeCanvas();
        } else if (op == "host.canvas") {
            ensureCanvas()->send({{"event", "panel"}, {"data", request.at("data")}});
        } else if (op == "host.title") {
            SetWindowTextW(window, wide(request.at("title")).c_str());
        } else if (op == "host.appearance") {
            theme = request.value("theme", "system");
            if (controls) controls->setTheme(theme);
            if (board) board->setTheme(theme);
            if (check) check->setTheme(theme);
            BOOL dark = theme == "dark";
            DwmSetWindowAttribute(window, DWMWA_USE_IMMERSIVE_DARK_MODE, &dark, sizeof(dark));
        } else if (op == "host.fonts") {
            reply({{"ok", true}, {"data", systemFonts(window)}});
            return;
        } else if (op == "host.copy") {
            copyText(window, wide(request.at("text")));
        } else if (op == "host.pickCreate" || op == "host.pickOpen") {
            const bool create = op == "host.pickCreate";
            const auto path = chooseFile(window, create);
            if (!path.empty()) {
                core->submit({{"op", create ? "create" : "open"}, {"path", utf8(path.native())}}, reply);
                return;
            }
        } else if (op == "host.check") {
            core->submit({{"op", "buildUI"}}, [this, reply](Json result) {
                if (result.value("ok", false)) openCheck(wide(result.at("data").at("file")));
                reply(std::move(result));
            });
            return;
        } else if (op == "host.endCheck") {
            closeCheck();
        } else if (op == "open" || op == "create" || op == "buildUI" || op == "closeUI" || op == "showUI") {
            throw std::runtime_error("OS からの操作が必要です。");
        } else {
            if (op == "close") {
                closeCheck();
                resetCanvas();
            }
            core->submit(std::move(request), reply);
            return;
        }
        reply({{"ok", true}, {"data", nullptr}});
    } catch (const std::exception& ex) {
        if (id) reply({{"ok", false}, {"error", ex.what()}});
        else event("error", ex.what());
    }
}

void Editor::shortcut(int key, bool shift) {
    int id = key == 'N' ? (shift ? NewWindow : NewProject) : key == 'O' ? (shift ? Sample : Open) :
             key == VK_F5 ? Refresh : key == VK_OEM_COMMA ? Settings : Check;
    PostMessageW(window, WM_COMMAND, id, 0);
}
void Editor::command(int id) {
    switch (id) {
        case NewProject: event("command", "new-project"); break;
        case Open: event("command", "open-project"); break;
        case Sample: event("command", "sample"); break;
        case NewWindow:
            if (reinterpret_cast<INT_PTR>(ShellExecuteW(window, L"open", executable().c_str(), nullptr, nullptr, SW_SHOW)) <= 32)
                throw std::runtime_error("新規ウィンドウを開けません。");
            break;
        case Exit: quit(); break;
        case Undo: event("command", "undo"); break;
        case Redo: event("command", "redo"); break;
        case Refresh: event("command", "reload"); break;
        case Settings: event("command", "settings"); break;
        case Check: event("command", "check"); break;
        case Design: event("command", "design"); break;
    }
}

void Editor::recover(const std::string& reason) {
    if (onError) { onError(reason); return; }
    if (prompting) return;
    prompting = true;
    const auto message = wide(reason + "\n\n再試行すると、保存済みのプロジェクトを同じウィンドウで再表示します。");
    const int action = MessageBoxW(window, message.c_str(), L"OpenGraphite", MB_ICONERROR | MB_RETRYCANCEL);
    prompting = false;
    if (action != IDRETRY || !environment || !core) { quit(1); return; }
    resetCanvas();
    if (controls) controls->close();
    setupControls();
    core->submit({{"op", "state"}}, [this](Json state) {
        if (state.value("ok", false)) event("opened", state.dump());
    });
}
} // namespace og
