# 发布时重映射 Rust 错误信息中的本地绝对路径，避免将用户名写入公开产物。
$ErrorActionPreference = 'Stop'
$previous = $env:CARGO_ENCODED_RUSTFLAGS
Push-Location $PSScriptRoot
try {
    $env:CARGO_ENCODED_RUSTFLAGS = @(
        '-C', 'target-feature=+crt-static',
        "--remap-path-prefix=$env:USERPROFILE=/user",
        "--remap-path-prefix=$PSScriptRoot=/workspace"
    ) -join [char]31
    cargo build --locked --release
    if ($LASTEXITCODE -ne 0) { throw 'Release build failed' }
    $exe = Resolve-Path 'target/release/FocusHighlight.exe'
    $image = [Text.Encoding]::UTF8.GetString([IO.File]::ReadAllBytes($exe))
    if ($image.Contains($env:USERPROFILE) -or $image.Contains($PSScriptRoot)) {
        throw 'Local build path found in binary'
    }
    Get-FileHash $exe | Format-List
    (Get-Item $exe).Length
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previous
    Pop-Location
}
