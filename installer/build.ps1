param([string]$MakeNSIS = "makensis.exe")
$ErrorActionPreference = 'Stop'
Push-Location (Split-Path -Parent $PSScriptRoot)
try {
    if (-not (Get-Command cargo.exe -ErrorAction SilentlyContinue)) {
        $env:Path = "$HOME\.cargo\bin;$env:Path"
    }
    if (-not $env:GPUI_FXC_PATH) {
        $sdk = Get-ChildItem "${env:ProgramFiles(x86)}\Windows Kits\10\bin\*\x64\fxc.exe" |
            Sort-Object FullName -Descending | Select-Object -First 1
        if ($sdk) { $env:GPUI_FXC_PATH = $sdk.FullName }
    }
    if (-not (Get-Command $MakeNSIS -ErrorAction SilentlyContinue)) {
        $MakeNSIS = "${env:ProgramFiles(x86)}\NSIS\makensis.exe"
    }
    if (-not (Get-Command $MakeNSIS -ErrorAction SilentlyContinue)) {
        throw 'Install NSIS 3 or specify -MakeNSIS with the path to makensis.exe.'
    }
    if (-not (rustc -vV | Select-String '^host: x86_64-pc-windows-msvc$')) {
        throw 'Use the x86_64-pc-windows-msvc Rust toolchain.'
    }
    cargo test --locked --release
    if ($LASTEXITCODE) { throw 'Tests failed.' }
    cargo build --locked --release
    if ($LASTEXITCODE) { throw 'Build failed.' }
    New-Item -ItemType Directory -Path dist -Force | Out-Null
    & $MakeNSIS /INPUTCHARSET UTF8 installer\setup.nsi
    if ($LASTEXITCODE) { throw 'NSIS failed.' }
    Get-FileHash -Algorithm SHA256 dist\*-Setup-x64.exe
} finally {
    Pop-Location
}
