# Builds dist\Sound-To-Phone.exe and dist\SHA256SUMS.txt
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Static C runtime, and no local user paths inside the EXE.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
$flags = '-C', 'target-feature=+crt-static', "--remap-path-prefix=$cargoHome=cargo", "--remap-path-prefix=$PSScriptRoot=src"
$env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
try {
    cargo test --locked
    if ($LASTEXITCODE) { throw 'Tests failed' }
    cargo build --release --locked
    if ($LASTEXITCODE) { throw 'Build failed' }
} finally {
    Remove-Item Env:CARGO_ENCODED_RUSTFLAGS
}

New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item target\release\sound-to-phone.exe dist\Sound-To-Phone.exe -Force
$hash = (Get-FileHash dist\Sound-To-Phone.exe -Algorithm SHA256).Hash.ToLower()
Set-Content dist\SHA256SUMS.txt "$hash  Sound-To-Phone.exe`n" -NoNewline -Encoding ascii
Get-Content dist\SHA256SUMS.txt
