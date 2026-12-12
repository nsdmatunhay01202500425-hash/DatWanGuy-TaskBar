$ErrorActionPreference = 'Stop'
$root = Join-Path $env:LOCALAPPDATA 'DatWanGuy\voice'
$source = Join-Path $PSScriptRoot 'voice\speak.py'
if (-not (Get-Command py -ErrorAction SilentlyContinue)) {
    throw 'Install Python 3.12 x64 (winget install --id Python.Python.3.12 -e), reopen PowerShell and retry.'
}
& py -3.12 -c "import struct; assert struct.calcsize('P') == 8"
if ($LASTEXITCODE -ne 0) { throw 'Python 3.12 x64 is required.' }
New-Item -ItemType Directory -Force -Path $root | Out-Null
$python = Join-Path $root 'venv\Scripts\python.exe'
if (-not (Test-Path $python)) {
    & py -3.12 -m venv (Join-Path $root 'venv')
    if ($LASTEXITCODE -ne 0) { throw 'Virtual environment creation failed.' }
}
& $python -m pip install 'kokoro-onnx==0.6.1' pywin32
if ($LASTEXITCODE -ne 0) { throw 'Kokoro dependency installation failed.' }
$release = 'https://github.com/thewh1teagle/kokoro-onnx/releases/download/model-files-v1.1'
foreach ($file in @('kokoro-v1.0.int8.onnx','voices-v1.0.bin')) {
    $target = Join-Path $root $file
    if (-not (Test-Path $target)) {
        & curl.exe --fail --location --retry 2 --output "$target.part" "$release/$file"
        if ($LASTEXITCODE -ne 0) { throw "Download failed: $file" }
        Move-Item -Force "$target.part" $target
    }
}
Copy-Item -Force $source (Join-Path $root 'speak.py')
$env:ONNX_PROVIDER = 'CPUExecutionProvider'
& $python -I (Join-Path $root 'speak.py') --test
if ($LASTEXITCODE -ne 0) { throw 'Kokoro synthesis test failed. See the Python error above.' }
Write-Host 'Kokoro installed and synthesis/playback test returned successfully. Launch DatWanGuy with npm run dev.'
