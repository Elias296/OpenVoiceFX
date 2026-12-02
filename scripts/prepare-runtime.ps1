[CmdletBinding()]
param([string]$Archive)
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot -Parent
$target = Join-Path $root 'apps/desktop/src-tauri/runtime'
$expected = '4B978D5065B85E7004B6C6F60CA494BD978FBE6836CBF0A0B52D82B61AB99638'
$url = 'https://api.nuget.org/v3-flatcontainer/microsoft.ml.onnxruntime/1.24.4/microsoft.ml.onnxruntime.1.24.4.nupkg'
$temporary = $false
if (!$Archive) {
    $Archive = Join-Path ([System.IO.Path]::GetTempPath()) "openvoicefx-ort-$([guid]::NewGuid()).nupkg"
    $temporary = $true
}
try {
    if ($temporary) {
        curl.exe --fail --location --silent --show-error --retry 2 $url -o $Archive
        if ($LASTEXITCODE -ne 0) { throw "Unable to download the Microsoft ONNX Runtime package." }
    }
    if ((Get-FileHash -LiteralPath $Archive -Algorithm SHA256).Hash -cne $expected) {
        throw 'ONNX Runtime package SHA-256 mismatch.'
    }
    Add-Type -AssemblyName System.IO.Compression.FileSystem
    [void][IO.Directory]::CreateDirectory($target)
    $zip = [IO.Compression.ZipFile]::OpenRead((Resolve-Path -LiteralPath $Archive).Path)
    try {
        $items = @{
            'runtimes/win-x64/native/onnxruntime.dll' = 'onnxruntime.dll'
            'runtimes/win-x64/native/onnxruntime_providers_shared.dll' = 'onnxruntime_providers_shared.dll'
            'LICENSE' = 'LICENSE-ONNXRUNTIME.txt'
            'ThirdPartyNotices.txt' = 'ThirdPartyNotices-ONNXRUNTIME.txt'
        }
        foreach ($name in $items.Keys) {
            $entry = $zip.GetEntry($name)
            if (!$entry) { throw "Missing $name in the ONNX Runtime package." }
            [IO.Compression.ZipFileExtensions]::ExtractToFile($entry, (Join-Path $target $items[$name]), $true)
        }
    } finally { $zip.Dispose() }
    Write-Output "ONNX Runtime is ready in $target"
} finally {
    if ($temporary -and (Test-Path -LiteralPath $Archive)) { Remove-Item -LiteralPath $Archive }
}
