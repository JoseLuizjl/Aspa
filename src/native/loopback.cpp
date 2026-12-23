#include <windows.h>
#include <audioclient.h>
#include <audioclientactivationparams.h>
#include <mmdeviceapi.h>
#include <wrl.h>
#include <cstdio>
#include <vector>

using namespace Microsoft::WRL;

class Activation final : public RuntimeClass<RuntimeClassFlags<ClassicCom>,
    IActivateAudioInterfaceCompletionHandler, FtmBase> {
public:
    HANDLE ready = CreateEventW(nullptr, TRUE, FALSE, nullptr);
    ~Activation() { if (ready) CloseHandle(ready); }
    STDMETHOD(ActivateCompleted)(IActivateAudioInterfaceAsyncOperation*) override {
        SetEvent(ready);
        return S_OK;
    }
};

static int stream(DWORD pid, HANDLE process, bool exclude, bool probe) {
    AUDIOCLIENT_ACTIVATION_PARAMS params{};
    params.ActivationType = AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK;
    params.ProcessLoopbackParams.TargetProcessId = pid;
    params.ProcessLoopbackParams.ProcessLoopbackMode = exclude
        ? PROCESS_LOOPBACK_MODE_EXCLUDE_TARGET_PROCESS_TREE
        : PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE;
    PROPVARIANT prop{};
    prop.vt = VT_BLOB;
    prop.blob.cbSize = sizeof(params);
    prop.blob.pBlobData = reinterpret_cast<BYTE*>(&params);
    auto handler = Make<Activation>();
    ComPtr<IActivateAudioInterfaceAsyncOperation> op;
    if (!handler || !handler->ready || FAILED(ActivateAudioInterfaceAsync(
            VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK, __uuidof(IAudioClient), &prop, handler.Get(), &op))) return 10;
    if (WaitForSingleObject(handler->ready, 5000) != WAIT_OBJECT_0) return 11;
    HRESULT hr;
    ComPtr<IUnknown> obj;
    ComPtr<IAudioClient> client;
    if (FAILED(op->GetActivateResult(&hr, &obj)) || FAILED(hr) || FAILED(obj.As(&client))) return 12;
    WAVEFORMATEX fmt{ WAVE_FORMAT_PCM, 1, 16000, 32000, 2, 16, 0 };
    DWORD flags = AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM;
    if (FAILED(client->Initialize(AUDCLNT_SHAREMODE_SHARED, flags, 2000000, 0, &fmt, nullptr))) return 13;
    ComPtr<IAudioCaptureClient> input;
    if (FAILED(client->GetService(IID_PPV_ARGS(&input)))) return 14;
    if (probe) return 0; // Verify activation without reading user audio.
    if (FAILED(client->Start())) return 14;

    // Process loopback may produce no packets at all while the source is quiet.
    std::vector<BYTE> silence(32000);
    while (WaitForSingleObject(process, 20) == WAIT_TIMEOUT) {
        UINT32 frames = 0;
        bool received = false;
        for (;;) {
            if (FAILED(input->GetNextPacketSize(&frames))) return 15;
            if (!frames) break;
            BYTE* data = nullptr;
            DWORD status = 0;
            if (FAILED(input->GetBuffer(&data, &frames, &status, nullptr, nullptr))) return 16;
            size_t bytes = static_cast<size_t>(frames) * 2;
            if (bytes > silence.size()) return 17;
            auto samples = (status & AUDCLNT_BUFFERFLAGS_SILENT) ? silence.data() : data;
            if (fwrite(samples, 1, bytes, stdout) != bytes) return 18;
            if (FAILED(input->ReleaseBuffer(frames))) return 19;
            received = true;
        }
        if (!received && fwrite(silence.data(), 1, 640, stdout) != 640) break;
        if (fflush(stdout)) break;
    }
    client->Stop();
    return 0;
}

int capture_process(DWORD pid, bool exclude, bool probe) {
    if (FAILED(CoInitializeEx(nullptr, COINIT_MULTITHREADED))) return 8;
    HANDLE process = OpenProcess(SYNCHRONIZE, FALSE, pid);
    int result = process ? stream(pid, process, exclude, probe) : 9;
    if (process) CloseHandle(process);
    CoUninitialize();
    return result;
}
