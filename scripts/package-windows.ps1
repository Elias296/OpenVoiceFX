[CmdletBinding()]
param(
    [string]$TargetDirectory,
    [string]$OutputDirectory,
    [string]$Version = '0.1.0'
)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
if (!$TargetDirectory) { $TargetDirectory = Join-Path $root 'target' }
if (!$OutputDirectory) { $OutputDirectory = Join-Path $root 'target/distribution' }
$release = Join-Path $TargetDirectory 'release'
$executable = Join-Path $release 'openvoicefx.exe'
$installer = Get-ChildItem (Join-Path $release 'bundle/nsis') -Filter "*_${Version}_x64-setup.exe" | Select-Object -First 1
if (!(Test-Path -LiteralPath $executable) -or !$installer) { throw 'Build the NSIS release before packaging.' }
$runtime = Join-Path $root 'apps/desktop/src-tauri/runtime'
$runtimeFiles = @('onnxruntime.dll', 'onnxruntime_providers_shared.dll', 'LICENSE-ONNXRUNTIME.txt', 'ThirdPartyNotices-ONNXRUNTIME.txt')
foreach ($file in $runtimeFiles) {
    if (!(Test-Path -LiteralPath (Join-Path $runtime $file))) { throw 'Prepare the release ONNX Runtime first.' }
}
Add-Type -AssemblyName System.IO.Compression.FileSystem
[void][IO.Directory]::CreateDirectory($OutputDirectory)
$zip = Join-Path $OutputDirectory "OpenVoiceFX-$Version-windows-x64-portable.zip"
$fileStream = [IO.File]::Open($zip, [IO.FileMode]::Create)
$archive = [IO.Compression.ZipArchive]::new($fileStream, [IO.Compression.ZipArchiveMode]::Create, $false)
try {
    $files = @{
        'OpenVoiceFX/OpenVoiceFX.exe' = $executable
        'OpenVoiceFX/LICENSE' = (Join-Path $root 'LICENSE')
        'OpenVoiceFX/THIRD_PARTY_NOTICES.md' = (Join-Path $root 'THIRD_PARTY_NOTICES.md')
    }
    foreach ($file in $runtimeFiles) { $files["OpenVoiceFX/runtime/$file"] = (Join-Path $runtime $file) }
    $notices = Join-Path $runtime 'THIRD_PARTY_LICENSES.txt'
    if (Test-Path -LiteralPath $notices) { $files['OpenVoiceFX/runtime/THIRD_PARTY_LICENSES.txt'] = $notices }
    foreach ($entry in $files.Keys | Sort-Object) {
        [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $files[$entry], $entry, [IO.Compression.CompressionLevel]::Optimal)
    }
    [void]$archive.CreateEntry('OpenVoiceFX/.portable')
} finally {
    $archive.Dispose()
    $fileStream.Dispose()
}
$setup = Join-Path $OutputDirectory "OpenVoiceFX-$Version-windows-x64-setup.exe"
Copy-Item -LiteralPath $installer.FullName -Destination $setup -Force
$lines = foreach ($file in @($setup, $zip)) {
    "{0}  {1}" -f (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash.ToLowerInvariant(), (Split-Path $file -Leaf)
}
$lines | Set-Content -LiteralPath (Join-Path $OutputDirectory 'SHA256SUMS.txt') -Encoding utf8NoBOM
