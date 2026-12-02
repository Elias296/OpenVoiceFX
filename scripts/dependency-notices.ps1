$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$target = Join-Path $root 'apps/desktop/src-tauri/runtime/THIRD_PARTY_LICENSES.txt'
$metadata = cargo metadata --locked --format-version 1 --manifest-path (Join-Path $root 'Cargo.toml') --filter-platform x86_64-pc-windows-msvc
if ($LASTEXITCODE -ne 0) { throw 'Cargo metadata failed.' }
$cargo = ($metadata -join "`n") | ConvertFrom-Json
$documents = [System.Collections.Generic.List[string]]::new()
$documents.Add('OpenVoiceFX third-party dependency notices')
function Add-Package([string]$Name, [string]$Version, [string]$License, [string]$Directory) {
    $documents.Add("`n=== $Name $Version | $License ===")
    $files = Get-ChildItem -LiteralPath $Directory -File | Where-Object { $_.Name -match '^(LICENSE|LICENCE|COPYING|NOTICE|OFL)([-._].*)?$' }
    foreach ($file in $files) {
        $documents.Add("[$($file.Name)]")
        $documents.Add((Get-Content -Raw -LiteralPath $file.FullName))
    }
}
foreach ($package in ($cargo.packages | Where-Object source | Sort-Object name, version)) {
    Add-Package $package.name $package.version $package.license (Split-Path $package.manifest_path -Parent)
}
$app = Join-Path $root 'apps/desktop'
Push-Location $app
try {
    $nodes = npm.cmd ls --omit=dev --all --parseable
    if ($LASTEXITCODE -ne 0) { throw 'npm metadata failed.' }
    foreach ($directory in ($nodes | Sort-Object -Unique)) {
        if ($directory -eq $app) { continue }
        $manifest = Join-Path $directory 'package.json'
        if (Test-Path -LiteralPath $manifest) {
            $package = Get-Content -Raw -LiteralPath $manifest | ConvertFrom-Json
            Add-Package $package.name $package.version $package.license $directory
        }
    }
} finally {
    Pop-Location
}
[IO.File]::WriteAllLines($target, $documents, [Text.UTF8Encoding]::new($false))
