#include "Core.hpp"

namespace og {
Core::Core(const fs::path& resources, const std::string& version, std::function<void(Action)> enqueue)
    : post(std::move(enqueue)) {
    const auto config = Json{{"resources", utf8(resources.native())},
                             {"version", OG_VERSION}, {"system", "WebView2 " + version}}.dump();
    handle = og_new(reinterpret_cast<const uint8_t*>(config.data()), config.size());
    if (!handle) throw std::runtime_error("OpenGraphite を初期化できません。保存先を確認してください。");
    try { thread = std::thread([this] { run(); }); }
    catch (...) { og_drop(handle); throw; }
}
Core::~Core() {
    {
        std::lock_guard lock(gate);
        stopped = true;
    }
    available.notify_one();
    if (thread.joinable()) thread.join();
    og_drop(handle);
}
void Core::run() {
    for (;;) {
        Action next;
        {
            std::unique_lock lock(gate);
            available.wait(lock, [this] { return stopped || !tasks.empty(); });
            if (tasks.empty()) return;
            next = std::move(tasks.front());
            tasks.pop_front();
        }
        next();
    }
}
Json Core::invoke(const Json& input) {
    const auto data = input.dump();
    struct Buffer {
        OGBuffer value;
        ~Buffer() { og_free(value); }
    } output{og_call(handle, reinterpret_cast<const uint8_t*>(data.data()), data.size())};
    const auto& value = output.value;
    if (!value.bytes || !value.len) throw std::runtime_error("編集結果を取得できません。");
    return Json::parse(value.bytes, value.bytes + value.len);
}
void Core::submit(Json input, std::function<void(Json)> complete) {
    std::lock_guard lock(gate);
    if (stopped) return;
    tasks.push_back([this, data = std::move(input), complete = std::move(complete)] {
        Json result;
        try { result = invoke(data); }
        catch (const std::exception& ex) { result = {{"ok", false}, {"error", ex.what()}}; }
        post([result = std::move(result), complete]() mutable { complete(std::move(result)); });
    });
    available.notify_one();
}
} // namespace og
