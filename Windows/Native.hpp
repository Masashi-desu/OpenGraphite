#pragma once
#include <windows.h>
#include <shlobj.h>
#include <wrl/client.h>
#include <WebView2.h>
#include <nlohmann/json.hpp>
#include <atomic>
#include <cmath>
#include <filesystem>
#include <functional>
#include <memory>
#include <stdexcept>
#include <string>
#include <vector>

namespace og {
namespace fs = std::filesystem;
using Microsoft::WRL::ComPtr;
using Json = nlohmann::json;
using Error = std::function<void(const std::string&)>;
using Action = std::function<void()>;

std::wstring wide(const std::string& value);
std::string utf8(std::wstring_view value);
fs::path executable();
fs::path support();
void require(HRESULT result, const char* step);
void initThread();
int runLoop();
bool previewUrl(std::wstring_view address, std::wstring_view revision = {});

// Strings returned by the WebView2 SDK or the system file picker.
struct Text {
    LPWSTR value = nullptr;
    Text() = default;
    Text(const Text&) = delete;
    Text& operator=(const Text&) = delete;
    ~Text() { CoTaskMemFree(value); }
    std::wstring str() const { return value ? value : L""; }
};

// Every callback runs on its owning STA. WebView2 retains a COM reference
// until completion or Close. Use weak captures for persistent event handlers.
template<class I, class Signature = decltype(&I::Invoke)> class Handler;
template<class I, class... A>
class Handler<I, HRESULT (STDMETHODCALLTYPE I::*)(A...)> final : public I {
    std::atomic<ULONG> count{1};
    const IID iid;
    Error onError;
    std::function<void(A...)> invoke;
public:
    Handler(REFIID id, Error error, std::function<void(A...)> fn)
        : iid(id), onError(std::move(error)), invoke(std::move(fn)) {}
    HRESULT STDMETHODCALLTYPE QueryInterface(REFIID id, void** out) override {
        if (!out) return E_POINTER;
        *out = nullptr;
        if (!IsEqualIID(id, iid) && !IsEqualIID(id, IID_IUnknown)) return E_NOINTERFACE;
        *out = static_cast<I*>(this);
        AddRef();
        return S_OK;
    }
    ULONG STDMETHODCALLTYPE AddRef() override { return ++count; }
    ULONG STDMETHODCALLTYPE Release() override {
        const ULONG n = --count;
        if (!n) delete this;
        return n;
    }
    HRESULT STDMETHODCALLTYPE Invoke(A... args) noexcept override {
        try {
            invoke(args...);
            return S_OK;
        } catch (const std::exception& ex) {
            if (onError) onError(ex.what());
            return E_FAIL;
        }
    }
};

template<class I, class F> ComPtr<I> callback(REFIID id, Error failure, F fn) {
    ComPtr<I> result;
    result.Attach(new Handler<I>(id, std::move(failure), std::move(fn)));
    return result;
}
#define OG_CALLBACK(I, failure, ...) og::callback<I>(IID_##I, failure, __VA_ARGS__).Get()

using Environment = ICoreWebView2Environment;
void createEnvironment(std::function<void(Environment*, const std::string&)> ready, Error failure);

enum class Role { Panel, Canvas, Check, Capture };

// Each surface owns a separate InPrivate profile. Only the application UI and
// the canvas shell have a message handler. Subframes never receive one.
class Surface : public std::enable_shared_from_this<Surface> {
    HWND host;
    Role role;
    fs::path folder;
    std::wstring source, domain;
    bool loaded = false;
    bool closing = false;
    bool visible = true;
    ComPtr<ICoreWebView2Controller> controller;
    ComPtr<ICoreWebView2> web;
    std::vector<std::wstring> pending;
    void configure(ICoreWebView2Controller* view);
    void events();
    void didLoad();
public:
    Error failure;
    Action ready;
    std::function<void(const Json&)> message;
    std::function<void(int, bool)> shortcut;
    std::function<void()> beforeLoad;
    Surface(HWND parent, Role kind, const fs::path& dir, Error error);
    ~Surface() { close(); }
    void start(Environment* environment, std::wstring pageOrUrl);
    void navigate();
    void resize(double scale);
    void show(bool shown);
    void send(const Json& packet);
    void setTheme(const std::string& theme);
    void evaluate(const std::wstring& expression, std::function<void(Json)> result);
    void protocol(const wchar_t* method, const Json& data, std::function<void(Json)> result);
    void close();
};
} // namespace og
