#include "Native.hpp"
#include <algorithm>
#include <charconv>
#include <cstdio>

namespace og {
std::wstring wide(const std::string& value) {
    if (value.empty()) return {};
    const int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, value.data(), int(value.size()), nullptr, 0);
    if (!n) throw std::runtime_error("UTF-8 を読み込めません。");
    std::wstring result(n, L'\0');
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, value.data(), int(value.size()), result.data(), n);
    return result;
}
std::string utf8(std::wstring_view value) {
    if (value.empty()) return {};
    const int n = WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value.data(), int(value.size()), nullptr, 0, nullptr, nullptr);
    if (!n) throw std::runtime_error("Unicode を読み込めません。");
    std::string result(n, '\0');
    WideCharToMultiByte(CP_UTF8, WC_ERR_INVALID_CHARS, value.data(), int(value.size()), result.data(), n, nullptr, nullptr);
    return result;
}
fs::path executable() {
    std::wstring path(32768, L'\0');
    const auto n = GetModuleFileNameW(nullptr, path.data(), DWORD(path.size()));
    if (!n || n >= path.size()) throw std::runtime_error("インストール先を確認してください。");
    path.resize(n);
    return path;
}
fs::path support() {
    std::wstring overridePath(32768, L'\0');
    const DWORD count = GetEnvironmentVariableW(L"OPENGRAPHITE_STATE_HOME", overridePath.data(), DWORD(overridePath.size()));
    if (count && count < overridePath.size()) {
        overridePath.resize(count);
        if (fs::path(overridePath).is_absolute()) return overridePath;
    }
    Text folder;
    require(SHGetKnownFolderPath(FOLDERID_LocalAppData, KF_FLAG_CREATE, nullptr, &folder.value), "LocalAppData");
    return fs::path(folder.str()) / L"OpenGraphite";
}
void require(HRESULT result, const char* step) {
    if (SUCCEEDED(result)) return;
    char code[32]{};
    std::snprintf(code, sizeof(code), " (0x%08lX)", static_cast<unsigned long>(result));
    throw std::runtime_error(std::string(step) + code);
}
void initThread() {
    SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_APPLICATION_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
    SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    require(CoInitializeEx(nullptr, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE), "COM");
}
int runLoop() {
    MSG message{};
    while (const int ok = GetMessageW(&message, nullptr, 0, 0)) {
        if (ok == -1) return 1;
        TranslateMessage(&message);
        DispatchMessageW(&message);
    }
    return static_cast<int>(message.wParam);
}

bool previewUrl(std::wstring_view url, std::wstring_view revision) {
    constexpr std::wstring_view host = L"http://127.0.0.1:";
    if (!url.starts_with(host)) return false;
    url.remove_prefix(host.size());
    auto end = url.find(L'/');
    if (!end || end > 5 || url.substr(0, end).find_first_not_of(L"0123456789") != url.npos) return false;
    auto port = std::stoi(std::wstring(url.substr(0, end)));
    if (port == 0 || port > 65535) return false;
    url.remove_prefix(end + 1);
    for (size_t length : {32U, 64U}) {
        if (url.find(L'/') != length) return false;
        auto value = url.substr(0, length);
        if (value.find_first_not_of(L"0123456789abcdef") != url.npos) return false;
        if (length == 64 && !revision.empty() && value != revision) return false;
        url.remove_prefix(length + 1);
    }
    return !url.empty() && url.find_first_of(L"\\?#") == url.npos;
}

void createEnvironment(std::function<void(Environment*, const std::string&)> ready, Error error) {
    auto path = support() / L"WebView2";
    fs::create_directories(path);
    require(CreateCoreWebView2EnvironmentWithOptions(nullptr, path.c_str(), nullptr,
        OG_CALLBACK(ICoreWebView2CreateCoreWebView2EnvironmentCompletedHandler, error,
            [ready](HRESULT hr, Environment* env) {
                require(hr, "WebView2 Evergreen ランタイムを確認してください。");
                if (!env) throw std::runtime_error("WebView2 を初期化できません。");
                Text version;
                require(env->get_BrowserVersionString(&version.value), "WebView2 version");
                ready(env, utf8(version.str()));
            })), "WebView2 Evergreen ランタイムを確認してください。");
}

Surface::Surface(HWND parent, Role kind, const fs::path& dir, Error error)
    : host(parent), role(kind), folder(dir), failure(std::move(error)) {}

void Surface::start(Environment* environment, std::wstring pageOrUrl) {
    const wchar_t* profile = role == Role::Panel ? L"Panel" : role == Role::Canvas ? L"Canvas" :
                             role == Role::Check ? L"Design" : L"Capture";
    if (role == Role::Capture) {
        if (!previewUrl(pageOrUrl)) throw std::runtime_error("プレビューの URL が不正です。");
        source = std::move(pageOrUrl);
    } else {
        domain = role == Role::Panel ? L"app.opengraphite.localhost" : role == Role::Canvas
            ? L"canvas.opengraphite.localhost" : L"design.opengraphite.localhost";
        // Each rebuild owns an origin; a different controller can still
        // share WebView2's in-memory HTTP cache for the Design profile.
        if (role == Role::Check) {
            static unsigned long long revision = 0;
            domain = L"check-" + std::to_wstring(++revision) + L"." + domain;
        }
        if (!fs::is_regular_file(folder / pageOrUrl)) throw std::runtime_error("画面資源がありません。 " + utf8(pageOrUrl));
        source = L"https://" + domain + L"/" + pageOrUrl;
    }
    ComPtr<ICoreWebView2Environment10> factory;
    require(environment->QueryInterface(IID_ICoreWebView2Environment10, reinterpret_cast<void**>(factory.GetAddressOf())),
            "WebView2 の更新が必要です。");
    ComPtr<ICoreWebView2ControllerOptions> options;
    require(factory->CreateCoreWebView2ControllerOptions(&options), "Controller options");
    require(options->put_ProfileName(profile), "Profile");
    require(options->put_IsInPrivateModeEnabled(TRUE), "InPrivate");
    require(factory->CreateCoreWebView2ControllerWithOptions(host, options.Get(),
        OG_CALLBACK(ICoreWebView2CreateCoreWebView2ControllerCompletedHandler, failure,
            [weak = weak_from_this()](HRESULT hr, ICoreWebView2Controller* view) {
                auto self = weak.lock();
                if (!self || self->closing) { if (view) view->Close(); return; }
                require(hr, "WebView2 controller");
                if (!view) throw std::runtime_error("WebView2 の表示領域がありません。");
                self->configure(view);
            })), "WebView2 controller");
}

void Surface::configure(ICoreWebView2Controller* view) {
    controller = view;
    require(view->get_CoreWebView2(&web), "WebView2");
    ComPtr<ICoreWebView2Settings> settings;
    require(web->get_Settings(&settings), "WebView2 settings");
    require(settings->put_IsWebMessageEnabled(role == Role::Panel || role == Role::Canvas), "WebMessageEnabled");
    settings->put_AreHostObjectsAllowed(FALSE);
    settings->put_AreDefaultScriptDialogsEnabled(FALSE);
    settings->put_AreDevToolsEnabled(FALSE);
    settings->put_IsZoomControlEnabled(FALSE);
    settings->put_IsStatusBarEnabled(FALSE);
    settings->put_AreDefaultContextMenusEnabled(FALSE);
    if (role != Role::Capture) {
        ComPtr<ICoreWebView2_3> mapper;
        require(web->QueryInterface(IID_ICoreWebView2_3, reinterpret_cast<void**>(mapper.GetAddressOf())), "WebView2 mapping");
        require(mapper->SetVirtualHostNameToFolderMapping(domain.c_str(), folder.c_str(),
            COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY), "WebView2 resources");
    }
    events();
    resize(role == Role::Capture ? 1 : GetDpiForWindow(host) / 96.0);
    show(visible);
    if (beforeLoad) beforeLoad();
    else navigate();
}
void Surface::navigate() {
    loaded = false;
    require(web->Navigate(source.c_str()), "WebView2 navigation");
}
void Surface::resize(double scale) {
    if (!controller) return;
    RECT bounds{};
    GetClientRect(host, &bounds);
    if (bounds.right <= 0 || bounds.bottom <= 0) return;
    ComPtr<ICoreWebView2Controller3> sized;
    if (SUCCEEDED(controller->QueryInterface(IID_ICoreWebView2Controller3, reinterpret_cast<void**>(sized.GetAddressOf())))) {
        sized->put_BoundsMode(COREWEBVIEW2_BOUNDS_MODE_USE_RAW_PIXELS);
        sized->put_ShouldDetectMonitorScaleChanges(FALSE);
        sized->put_RasterizationScale(scale);
    }
    controller->put_Bounds(bounds);
    controller->NotifyParentWindowPositionChanged();
}
void Surface::setTheme(const std::string& theme) {
    if (!web) return;
    ComPtr<ICoreWebView2_13> api;
    ComPtr<ICoreWebView2Profile> profile;
    if (SUCCEEDED(web->QueryInterface(IID_ICoreWebView2_13, reinterpret_cast<void**>(api.GetAddressOf()))) &&
        SUCCEEDED(api->get_Profile(&profile))) {
        profile->put_PreferredColorScheme(theme == "dark" ? COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK :
            theme == "light" ? COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT : COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO);
    }
}
void Surface::show(bool shown) {
    visible = shown;
    if (controller) controller->put_IsVisible(visible);
}
void Surface::close() {
    closing = true;
    if (controller) controller->Close();
    controller.Reset();
    web.Reset();
    pending.clear();
}


void Surface::events() {
    const auto weak = weak_from_this();
    EventRegistrationToken token{};
    require(web->add_NavigationStarting(OG_CALLBACK(ICoreWebView2NavigationStartingEventHandler, failure,
        [weak](ICoreWebView2*, ICoreWebView2NavigationStartingEventArgs* args) {
            Text url;
            auto self = weak.lock();
            if (!self || FAILED(args->get_Uri(&url.value)) || self->source != url.str()) args->put_Cancel(TRUE);
            else self->loaded = false;
        }), &token), "Navigation");
    require(web->add_FrameNavigationStarting(OG_CALLBACK(ICoreWebView2NavigationStartingEventHandler, failure,
        [weak](ICoreWebView2*, ICoreWebView2NavigationStartingEventArgs* args) {
            auto self = weak.lock();
            Text url;
            if (!self || self->role != Role::Canvas || FAILED(args->get_Uri(&url.value)) ||
                (url.str() != L"about:blank" && !previewUrl(url.str()))) args->put_Cancel(TRUE);
        }), &token), "Frame navigation");
    require(web->add_NewWindowRequested(OG_CALLBACK(ICoreWebView2NewWindowRequestedEventHandler, failure,
        [](ICoreWebView2*, ICoreWebView2NewWindowRequestedEventArgs* args) {
            args->put_Handled(TRUE);
        }), &token), "Popups");
    require(web->add_PermissionRequested(OG_CALLBACK(ICoreWebView2PermissionRequestedEventHandler, failure,
        [](ICoreWebView2*, ICoreWebView2PermissionRequestedEventArgs* args) {
            args->put_State(COREWEBVIEW2_PERMISSION_STATE_DENY);
        }), &token), "Permissions");
    ComPtr<ICoreWebView2_4> downloads;
    require(web->QueryInterface(IID_ICoreWebView2_4, reinterpret_cast<void**>(downloads.GetAddressOf())), "Download policy");
    require(downloads->add_DownloadStarting(OG_CALLBACK(ICoreWebView2DownloadStartingEventHandler, failure,
        [](ICoreWebView2*, ICoreWebView2DownloadStartingEventArgs* args) {
            args->put_Cancel(TRUE);
            args->put_Handled(TRUE);
        }), &token), "Download policy");
    require(web->add_ProcessFailed(OG_CALLBACK(ICoreWebView2ProcessFailedEventHandler, failure,
        [weak](ICoreWebView2*, ICoreWebView2ProcessFailedEventArgs* args) {
            auto self = weak.lock();
            if (!self || self->closing) return;
            COREWEBVIEW2_PROCESS_FAILED_KIND kind{};
            args->get_ProcessFailedKind(&kind);
            if (kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED ||
                kind == COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED ||
                kind == COREWEBVIEW2_PROCESS_FAILED_KIND_FRAME_RENDER_PROCESS_EXITED) {
                self->loaded = false;
                self->failure("WebView2 の描画プロセスが停止しました。");
            }
        }), &token), "ProcessFailed");
    require(web->add_NavigationCompleted(OG_CALLBACK(ICoreWebView2NavigationCompletedEventHandler, failure,
        [weak](ICoreWebView2* current, ICoreWebView2NavigationCompletedEventArgs* args) {
            auto self = weak.lock();
            if (!self || self->closing) return;
            BOOL ok = FALSE;
            args->get_IsSuccess(&ok);
            if (!ok) {
                COREWEBVIEW2_WEB_ERROR_STATUS status{};
                args->get_WebErrorStatus(&status);
                if (status != COREWEBVIEW2_WEB_ERROR_STATUS_OPERATION_CANCELED)
                    self->failure("画面を読み込めません。WebView2 " + std::to_string(int(status)));
                return;
            }
            Text url;
            if (FAILED(current->get_Source(&url.value)) || url.str() != self->source) return;
            if (self->role == Role::Capture) self->didLoad();
            else {
                auto expression = self->role == Role::Check ? L"document.body.dataset.ready === 'true' && !window.OGHost" :
                    L"typeof window.OGHost?.receive === 'function'";
                self->evaluate(expression, [weak](Json result) {
                    if (auto live = weak.lock()) {
                        if (result != true) live->failure("画面のスクリプトが起動しませんでした。");
                        else live->didLoad();
                    }
                });
            }
        }), &token), "NavigationCompleted");
    if (role == Role::Check || role == Role::Capture) return;
    // This handler is registered on the main document only, never on frames.
    require(web->add_WebMessageReceived(OG_CALLBACK(ICoreWebView2WebMessageReceivedEventHandler, failure,
        [weak](ICoreWebView2* current, ICoreWebView2WebMessageReceivedEventArgs* args) {
            auto self = weak.lock();
            if (!self || self->closing || !self->message) return;
            Text sender, url, packet;
            if (FAILED(current->get_Source(&url.value)) || self->source != url.str() ||
                FAILED(args->get_Source(&sender.value)) || self->source != sender.str() ||
                FAILED(args->TryGetWebMessageAsString(&packet.value))) return;
            const auto bytes = utf8(packet.str());
            if (bytes.size() > 32 * 1024 * 1024) return;
            const auto data = Json::parse(bytes, nullptr, false);
            if (data.is_object() && data.contains("id") && data["id"].is_number_unsigned() &&
                data.contains("request") && data["request"].is_object()) self->message(data);
        }), &token), "WebMessageReceived");
    require(controller->add_AcceleratorKeyPressed(OG_CALLBACK(ICoreWebView2AcceleratorKeyPressedEventHandler, failure,
        [weak](ICoreWebView2Controller*, ICoreWebView2AcceleratorKeyPressedEventArgs* args) {
            auto self = weak.lock();
            if (!self || !self->shortcut) return;
            COREWEBVIEW2_KEY_EVENT_KIND kind{};
            UINT key{};
            args->get_KeyEventKind(&kind);
            args->get_VirtualKey(&key);
            if (kind != COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN) return;
            const bool control = GetKeyState(VK_CONTROL) < 0, shift = GetKeyState(VK_SHIFT) < 0;
            if (key == VK_F5 || (control && (key == 'N' || key == 'O' || key == VK_OEM_COMMA ||
                                             (shift && key == 'B')))) {
                args->put_Handled(TRUE);
                self->shortcut(int(key), shift);
            }
        }), &token), "AcceleratorKeyPressed");
}
void Surface::didLoad() {
    loaded = true;
    for (const auto& text : pending) require(web->PostWebMessageAsString(text.c_str()), "PostWebMessage");
    pending.clear();
    if (ready) ready();
}
void Surface::send(const Json& packet) {
    if (closing || role == Role::Capture || role == Role::Check) return;
    auto data = wide(packet.dump());
    if (!loaded) pending.emplace_back(std::move(data));
    else require(web->PostWebMessageAsString(data.c_str()), "PostWebMessage");
}

void Surface::evaluate(const std::wstring& expression, std::function<void(Json)> result) {
    if (!web) return;
    require(web->ExecuteScript(expression.c_str(), OG_CALLBACK(ICoreWebView2ExecuteScriptCompletedHandler, failure,
        [weak = weak_from_this(), result](HRESULT hr, LPCWSTR value) {
            auto self = weak.lock();
            if (!self || self->closing) return;
            require(hr, "WebView2 script");
            result(Json::parse(utf8(value ? value : L"null")));
        })), "ExecuteScript");
}
void Surface::protocol(const wchar_t* method, const Json& data, std::function<void(Json)> result) {
    if (!web || role != Role::Capture) throw std::runtime_error("撮影専用の操作です。");
    require(web->CallDevToolsProtocolMethod(method, wide(data.dump()).c_str(),
        OG_CALLBACK(ICoreWebView2CallDevToolsProtocolMethodCompletedHandler, failure,
            [weak = weak_from_this(), result](HRESULT hr, LPCWSTR value) {
                auto self = weak.lock();
                if (!self || self->closing) return;
                require(hr, "WebView2 capture");
                result(Json::parse(utf8(value ? value : L"null")));
            })), "Capture");
}
} // namespace og
