$ErrorActionPreference = 'Stop'
$headers = 'packages/whisper-headers'
$revision = '5eaee0cc9024eb9e9a99469199920c8b7f5cb9ec'
New-Item -ItemType Directory -Path $headers -Force | Out-Null
$files = @{
    'include/whisper.h' = 'A7D19F7FEB5BE52426628FF07E0602DE28A30DC4312D0D0603E1E536753F76DD'
    'ggml/include/ggml.h' = 'BDB0E75BE8EEB1FC14A742015025505F5810D8200CBB40BDA7E981101413440B'
    'ggml/include/ggml-cpu.h' = '316279E004CDEB8E6EF78599ACB602BF79A8ABDF897FED9FD1914808C1518C6E'
    'ggml/include/ggml-alloc.h' = 'D114067F9099C4A0E2BBC0625C676D4894D9CF0EA27168EE072C7DE0E71BB51D'
    'ggml/include/ggml-backend.h' = '34464DA4B46314C710CD634626578C6F2A6811431D41EDDAF5E8AA77082FEA2A'
}
foreach ($key in $files.Keys) {
    $file = Join-Path $headers (Split-Path $key -Leaf)
    if (!(Test-Path $file)) {
        $data = gh api "repos/ggml-org/whisper.cpp/contents/${key}?ref=$revision" --jq .content
        if ($LASTEXITCODE) { throw "Could not download $key. Check your connection and GitHub CLI sign-in." }
        [IO.File]::WriteAllBytes((Join-Path $PWD $file), [Convert]::FromBase64String(($data -join '')))
    }
    if ((Get-FileHash $file).Hash -ne $files[$key]) { throw "The checksum for $file does not match the expected header." }
}
$vswhere = "${env:ProgramFiles(x86)}\Microsoft Visual Studio\Installer\vswhere.exe"
$vs = & $vswhere -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath
if (!$vs) { throw 'Install Visual Studio C++ build tools with the Windows 11 SDK.' }
$setup = Join-Path $vs 'VC\Auxiliary\Build\vcvars64.bat'
& $env:ComSpec /d /c "call `"$setup`" >nul && cl /nologo /EHsc /O2 /MT /std:c++17 /Ipackages\whisper-headers /Fopackages\ /Febin\recognition\aspa-engine.exe src\native\recognition.cpp src\native\loopback.cpp mmdevapi.lib ole32.lib"
if ($LASTEXITCODE) { throw 'Could not compile aspa-engine.exe. Check the C++ compiler output above.' }
