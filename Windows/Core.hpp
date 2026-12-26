#pragma once
#include "Native.hpp"
#include <OpenGraphite.h>
#include <condition_variable>
#include <deque>
#include <mutex>
#include <thread>

namespace og {
// One FIFO worker per document window owns its Rust handle. COM references
// never cross this queue, and all completed responses return to the STA.
class Core {
    OGWindow* handle = nullptr;
    std::function<void(Action)> post;
    std::condition_variable available;
    std::mutex gate;
    std::deque<Action> tasks;
    bool stopped = false;
    std::thread thread;
    void run();
    Json invoke(const Json& input);

public:
    Core(const fs::path& resources, const std::string& version, std::function<void(Action)> enqueue);
    Core(const Core&) = delete;
    Core& operator=(const Core&) = delete;
    ~Core();
    void submit(Json input, std::function<void(Json)> complete);
};
} // namespace og
