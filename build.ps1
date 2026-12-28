param(
    [Parameter(Mandatory)][string]$Python,
    [string]$Destination = 'dist\Sonora'
)
$ErrorActionPreference = 'Stop'
$Python = (Resolve-Path -LiteralPath $Python).Path
$pythonHome = Split-Path $Python
$assets = (Resolve-Path -LiteralPath 'bin').Path
foreach ($asset in 'ffmpeg.exe','node.exe','ggml-tiny.bin','ggml-base.bin','ggml-small.bin','translate-en_ru-1_9\model\model.bin','translate-en_ru-1_9\sentencepiece.model') {
    if (!(Test-Path -LiteralPath (Join-Path $assets $asset))) { throw "Missing $asset" }
}
if (Test-Path -LiteralPath $Destination) { throw 'Choose an empty destination path.' }
$install = (New-Item -ItemType Directory -Path $Destination).FullName
$runtime = (New-Item -ItemType Directory -Path "$install\runtime").FullName
Copy-Item "$pythonHome\python312.dll","$pythonHome\python3.dll","$pythonHome\vcruntime140*.dll","$pythonHome\LICENSE.txt" $install
Copy-Item "$pythonHome\DLLs" $runtime -Recurse
robocopy "$pythonHome\Lib" "$runtime\Lib" /E /XD site-packages __pycache__ test tkinter idlelib ensurepip turtledemo /R:1 /W:1 | Out-Null
if ($LASTEXITCODE -ge 8) { throw 'Standard library copy failed' }
uv pip install --python $Python --target "$runtime\packages" --only-binary=:all: -r runtime-requirements.txt
if ($LASTEXITCODE) { throw 'Runtime installation failed' }
@('runtime\Lib','runtime\DLLs','runtime\packages') | Set-Content "$install\python312._pth" -Encoding ascii
Copy-Item -LiteralPath $assets -Destination $install -Recurse
$env:PYO3_PYTHON = $Python
$env:SONORA_TEST_BIN = $assets
$env:PATH = "$install;$env:PATH"
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$PWD=/build" + [char]31 + "--remap-path-prefix=$env:USERPROFILE=/developer"
cargo fmt --check
if ($LASTEXITCODE) { throw 'Formatting check failed' }
cargo test --locked --release -- --include-ignored
if ($LASTEXITCODE) { throw 'Tests failed' }
cargo clippy --locked --release --all-targets -- -D warnings
if ($LASTEXITCODE) { throw 'Lint failed' }
cargo build --locked --release
if ($LASTEXITCODE) { throw 'Build failed' }
Copy-Item 'target\release\Sonora.exe' $install
Write-Output "Built $install\Sonora.exe"
