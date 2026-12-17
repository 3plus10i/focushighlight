# 在 target 内准备一次性对照工程，发布工程始终只依赖 glow。
param([ValidateSet("wgpu","z")][string]$Variant="wgpu")
$ErrorActionPreference='Stop'
Set-Location "$PSScriptRoot\.."
$dest="target\compare-$Variant"
New-Item -ItemType Directory -Path $dest -Force | Out-Null
Copy-Item -Path src,Cargo.toml,Cargo.lock,build.rs -Destination $dest -Recurse -Force
if($Variant -eq 'wgpu'){
    $toml=(Get-Content Cargo.toml -Raw).Replace('["glow"]','["wgpu"]')
    Set-Content "$dest\Cargo.toml" $toml -Encoding utf8NoBOM
    $panel=(Get-Content src\panel.rs -Raw).Replace('Renderer::Glow','Renderer::Wgpu')
    Set-Content "$dest\src\panel.rs" $panel -Encoding utf8NoBOM
}else{
    $env:CARGO_PROFILE_RELEASE_OPT_LEVEL="z"
}
cargo build --release --manifest-path "$dest\Cargo.toml" --quiet
if($LASTEXITCODE){exit $LASTEXITCODE}
Get-Item "$dest\target\release\FocusHighlight.exe" | Select-Object FullName,Length
