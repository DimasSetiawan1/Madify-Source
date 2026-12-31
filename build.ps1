# Builds Madify.exe and Madify-Setup.exe into dist\.  Usage: .\build.ps1 [-Test] [-Target windows|linux]
#   -Target linux menjalankan build di WSL (butuh distro Linux + toolchain GTK/WebKit terpasang).
param(
  [switch]$Test,
  [ValidateSet('windows', 'linux', 'auto')][string]$Target = 'auto'
)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot

# Target bawaan: OS tempat skrip ini jalan.
if ($Target -eq 'auto') {
  $Target = if ($env:OS -eq 'Windows_NT') { 'windows' } else { 'linux' }
}

# Build Linux dari Windows harus lewat WSL: butuh linker GNU dan pustaka sistem Linux.
if ($Target -eq 'linux') {
  $wsl = Get-Command wsl -ErrorAction SilentlyContinue
  if (-not $wsl) { throw "Build linux butuh WSL. Pasang WSL lalu jalankan: ./build.sh linux" }
  $here = (Get-Location).Path -replace '\\', '/'
  # C:\project\madify -> /mnt/c/project/madify
  $wslPath = '/mnt/' + $here.Substring(0, 1).ToLower() + $here.Substring(2)
  $testArg = if ($Test) { ' -t' } else { '' }
  # Cek prasyarat lebih dulu supaya pesan galatnya jelas, bukan "cargo: command not found".
  & wsl bash -lc "command -v cargo >/dev/null" 2>&1 | Out-Null
  if ($LASTEXITCODE) {
    throw "WSL belum punya Rust. Jalankan di dalam WSL: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh && sudo apt install -y libgtk-3-dev libwebkit2gtk-4.1-dev"
  }
  & wsl bash -lc "cd '$wslPath' && ./build.sh linux$testArg"
  if ($LASTEXITCODE) { throw "build.sh linux gagal (exit $LASTEXITCODE)" }
  return
}

# Nama ini tidak boleh `$target`: PowerShell tidak membedakan huruf besar/kecil,
# jadi variabel lokal akan bentrok dengan parameter `-Target`.
$targetDir = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
function Invoke-Cargo {
  $old = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try { & cargo @args 2>&1 | ForEach-Object { if ($_ -is [System.Management.Automation.ErrorRecord]) { $_.ToString() } else { $_ } } } finally { $ErrorActionPreference = $old }
  if ($LASTEXITCODE) { throw "cargo $args failed" }
}

# Keep local folder names out of the released programs.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
# vcruntime140.dll is linked in because a clean Windows does not have it. The rest (ucrt) comes with Windows 10.
$env:RUSTFLAGS = "-C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:libucrt.lib -C link-arg=/DEFAULTLIB:ucrt.lib --remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$PSScriptRoot=madify"
New-Item -ItemType Directory -Force dist | Out-Null
if ($Test) { Invoke-Cargo test -p madify }
Invoke-Cargo build --release -p madify
Copy-Item "$targetDir\release\madify.exe" dist\Madify.exe -Force
# The installer embeds dist\Madify.exe, so it is built second.
Invoke-Cargo build --release -p madify-setup
Copy-Item "$targetDir\release\madify-setup.exe" dist\Madify-Setup.exe -Force
Get-ChildItem dist\*.exe | ForEach-Object { '{0,-18} {1,8:N0} KB  {2}' -f $_.Name, ($_.Length / 1KB), (Get-FileHash $_ -Algorithm SHA256).Hash }
