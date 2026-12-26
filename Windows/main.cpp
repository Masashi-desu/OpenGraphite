#include "Editor.hpp"
#include <shellapi.h>

int WINAPI wWinMain(HINSTANCE, HINSTANCE, PWSTR, int) {
    using namespace og;
    try {
        initThread();
        int argc{};
        LPWSTR* argv = CommandLineToArgvW(GetCommandLineW(), &argc);
        const fs::path file = argc == 2 ? fs::path(argv[1]) : fs::path{};
        if (argv) LocalFree(argv);
        const auto directory = executable().parent_path();
        int code = Editor(directory, file.empty() ? file : fs::absolute(file)).run(true);
        CoUninitialize();
        return code;
    } catch (const std::exception& ex) {
        MessageBoxW(nullptr, wide(ex.what()).c_str(), L"OpenGraphite", MB_ICONERROR);
        return 1;
    }
}
