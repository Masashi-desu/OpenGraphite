#pragma once
#include "Core.hpp"

namespace og {
class Editor {
public:
    Editor(fs::path resources, fs::path project = {});
    ~Editor();
    int run(bool visible);
    void event(const std::string& name, const Json& value);
    void quit(int result = 0);
    void post(Action action);
    const auto& panel() const { return controls; }
    const auto& canvas() const { return board; }
    const auto& design() const { return check; }
    Action onReady;
    Error onError;
    Action onTick;

private:
    fs::path resources, project;
    HWND window{}, panelWindow{}, canvasWindow{}, checkWindow{};
    double scale = 1;
    bool shown = false, prompting = false;
    std::string theme;
    std::atomic_bool done{false};
    std::mutex gate;
    std::deque<Action> tasks;
    ComPtr<Environment> environment;
    std::unique_ptr<Core> core;
    std::shared_ptr<Surface> controls, board, check, pendingCheck;
    Json frame;
    Error fail;

    static LRESULT CALLBACK procedure(HWND window, UINT message, WPARAM wParam, LPARAM lParam);
    LRESULT dispatch(HWND target, UINT message, WPARAM wParam, LPARAM lParam);
    void pump();
    void initialized(Environment* env, const std::string& version);
    void setupControls();
    std::shared_ptr<Surface> ensureCanvas();
    void openCheck(const fs::path& index);
    void closeCheck();
    void resetCanvas();
    void placeCanvas();
    void layout();
    void handle(Json packet);
    void shortcut(int key, bool shift);
    void command(int id);
    void recover(const std::string& reason);
};
} // namespace og
