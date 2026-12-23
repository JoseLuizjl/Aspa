#ifdef _WIN32
#define NOMINMAX
#include <windows.h>
#include <fcntl.h>
#include <io.h>
#endif
#include <cstdio>
#include <cstdint>
#include <cstdlib>
#include <cstring>
#include <string>
#include <vector>
#include "whisper.h"

#ifdef _WIN32
int capture_process(DWORD pid, bool exclude, bool probe);
#endif

static int recognize(int threads) {
#ifdef _WIN32
    HMODULE module = LoadLibraryW(L"whisper.dll");
    if (!module) return 2;
    auto backend = GetModuleHandleW(L"ggml.dll");
    if (!backend) return 5;
    auto load = reinterpret_cast<void (*)(const char*)>(GetProcAddress(backend, "ggml_backend_load_all_from_path"));
    if (!load) return 6;
    load(".");
#define IMPORT(name) auto name = reinterpret_cast<decltype(&::name)>(GetProcAddress(module, #name)); if (!name) return 3
    IMPORT(whisper_context_default_params);
    IMPORT(whisper_init_from_file_with_params);
    IMPORT(whisper_full_default_params);
    IMPORT(whisper_full);
    IMPORT(whisper_full_n_segments);
    IMPORT(whisper_full_get_segment_text);
    IMPORT(whisper_free);
#undef IMPORT
#endif
    auto config = whisper_context_default_params();
    config.use_gpu = false;
    auto ctx = whisper_init_from_file_with_params("ggml-tiny-q5_1.bin", config);
    if (!ctx) return 4;

    // Each request carries a language code and 16 kHz signed mono samples.
    int32_t count;
    while (fread(&count, sizeof(count), 1, stdin) == 1) {
        char lang[3]{};
        if (count < 1 || count > 26 * 16000 || fread(lang, 1, 2, stdin) != 2) break;
        if (strcmp(lang, "en") && strcmp(lang, "pt") && strcmp(lang, "ru")) break;
        std::vector<int16_t> pcm(count);
        if (fread(pcm.data(), sizeof(int16_t), count, stdin) != static_cast<size_t>(count)) break;
        std::vector<float> samples(count);
        for (int i = 0; i < count; ++i) samples[i] = pcm[i] / 32768.0f;
        auto params = whisper_full_default_params(WHISPER_SAMPLING_GREEDY);
        params.n_threads = threads;
        params.language = lang;
        params.no_context = true;
        params.translate = false;
        params.greedy.best_of = 1;
        params.temperature_inc = 0.0f;
        params.suppress_nst = true;
        params.audio_ctx = (count / 320 + 96 < 384) ? 384 : count / 320 + 96;
        params.print_progress = params.print_realtime = params.print_timestamps = false;
        std::string text;
        if (whisper_full(ctx, params, samples.data(), count)) break;
        for (int i = 0; i < whisper_full_n_segments(ctx); ++i) {
            const char* segment = whisper_full_get_segment_text(ctx, i);
            if (!text.empty() && segment[0] != ' ') text += '\n';
            text += segment;
        }
        int32_t length = static_cast<int32_t>(text.size());
        if (fwrite(&length, sizeof(length), 1, stdout) != 1 ||
            fwrite(text.data(), 1, length, stdout) != text.size() || fflush(stdout)) break;
    }
    whisper_free(ctx);
    return 0;
}

int main(int argc, char** argv) {
#ifdef _WIN32
    _setmode(_fileno(stdin), _O_BINARY);
    _setmode(_fileno(stdout), _O_BINARY);
#endif
    if (argc == 1) return recognize(1);
    if (argc == 3 && !strcmp(argv[1], "--threads")) {
        int n = atoi(argv[2]);
        return n >= 1 && n <= 8 ? recognize(n) : 1;
    }
#ifdef _WIN32
    if (argc != 3) return 1;
    const bool probe = !strcmp(argv[1], "--probe") || !strcmp(argv[1], "--probe-others");
    const bool exclude = !strcmp(argv[1], "--capture-others") || !strcmp(argv[1], "--probe-others");
    if (!probe && !exclude && strcmp(argv[1], "--capture")) return 1;
    if (strspn(argv[2], "0123456789") != strlen(argv[2])) return 1;
    auto pid = strtoull(argv[2], nullptr, 10);
    if (!pid || pid > MAXDWORD) return 1;
    return capture_process(static_cast<DWORD>(pid), exclude, probe);
#else
    return 1;
#endif
}
