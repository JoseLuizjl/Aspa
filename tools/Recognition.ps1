$ErrorActionPreference = 'Stop'
$target = 'bin/recognition'
New-Item -ItemType Directory -Force -Path $target | Out-Null

function Confirm-RecognitionFile($path, $expected) {
    if ((Get-FileHash -LiteralPath $path).Hash -ne $expected) {
        throw "The checksum for $path does not match. Download the file again."
    }
}

$archive = 'packages/whisper-b5907.zip'
if (!(Test-Path $archive)) {
    gh release download b5907 --repo ggml-org/whisper.cpp -p whisper-bin-x64.zip -O $archive
    if ($LASTEXITCODE) { throw 'Could not download whisper.cpp. Check your connection and GitHub CLI sign-in.' }
}
Confirm-RecognitionFile $archive 'ECCA07B277D943E9B9F4712856A144B857271A6B333104E511E1988E80DB582B'
Expand-Archive $archive packages/whisper-b5907 -Force
$cli = Get-ChildItem packages/whisper-b5907 -Recurse -Filter whisper-cli.exe
if (!$cli) { throw 'The extracted archive does not contain whisper-cli.exe.' }
Copy-Item "$($cli.DirectoryName)/ggml*.dll","$($cli.DirectoryName)/whisper.dll" $target

$model = 'packages/ggml-tiny-q5_1.bin'
if (!(Test-Path $model)) {
    Invoke-WebRequest 'https://huggingface.co/ggerganov/whisper.cpp/resolve/main/ggml-tiny-q5_1.bin' -OutFile $model
}
Confirm-RecognitionFile $model '818710568DA3CA15689E31A743197B520007872FF9576237BDA97BD1B469C3D7'
Copy-Item $model $target

function Copy-RecognitionLicense($name, $repo, $ref, $hash) {
    $path = "packages/whisper-$name-LICENSE.txt"
    if (!(Test-Path $path)) {
        $data = gh api "repos/$repo/contents/LICENSE?ref=$ref" --jq .content
        if ($LASTEXITCODE) { throw "Could not download the license for $repo." }
        [IO.File]::WriteAllBytes((Join-Path $PWD $path), [Convert]::FromBase64String(($data -join '')))
    }
    Confirm-RecognitionFile $path $hash
    Copy-Item $path $target
}
Copy-RecognitionLicense cpp ggml-org/whisper.cpp b5907 '94F29BBED6A22C35B992C5C6EBF0E7C92F13B836B90F36F461C9CF2F0F1D010D'
Copy-RecognitionLicense model openai/whisper main 'B5D65A59060E68C4FF940E1EDDFA6F94B2D68FDF58ED7F4DD57721C997E35E9D'
