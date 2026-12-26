param([switch]$SkipBuild, [switch]$Installer)
$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
if (!$SkipBuild) {
    npm run build
    if ($LASTEXITCODE) { throw 'Frontend build failed' }
    cargo build --locked --release --manifest-path src-tauri/Cargo.toml --features custom-protocol
    if ($LASTEXITCODE) { throw 'Native build failed' }
}
$build = 'src-tauri/target/release'
$version = (Get-Content -Raw src-tauri/tauri.conf.json | ConvertFrom-Json).version
$dest = 'release/DiskLens'
$zip = "release/DiskLens-$version-windows-x64.zip"
$null = New-Item -ItemType Directory -Force -Path "$dest/binaries"
Copy-Item -LiteralPath "$build/disklens.exe" -Destination "$dest/DiskLens.exe" -Force
if (Test-Path -LiteralPath "$build/WebView2Loader.dll") {
    Copy-Item -LiteralPath "$build/WebView2Loader.dll" -Destination $dest -Force
}
foreach ($file in 'smartctl.exe','drivedb.h','AUTHORS.txt','COPYING.txt','smartmontools-7.5.tar.gz') {
    Copy-Item -LiteralPath "src-tauri/binaries/$file" -Destination "$dest/binaries" -Force
}
Copy-Item -LiteralPath README.md -Destination $dest -Force
node scripts/notices.mjs "$dest/THIRD-PARTY.txt"
if ($LASTEXITCODE) { throw 'Could not collect dependency notices' }
# Only archive the explicit release files, never local screenshots or databases.
$items = @('DiskLens.exe','THIRD-PARTY.txt','README.md','binaries/smartctl.exe','binaries/drivedb.h',
           'binaries/AUTHORS.txt','binaries/COPYING.txt','binaries/smartmontools-7.5.tar.gz')
if (Test-Path -LiteralPath "$build/WebView2Loader.dll") { $items += 'WebView2Loader.dll' }
Add-Type -AssemblyName System.IO.Compression.FileSystem
$stream = [System.IO.File]::Create([IO.Path]::GetFullPath((Join-Path $PWD $zip)))
try {
    $archive = [IO.Compression.ZipArchive]::new($stream,[IO.Compression.ZipArchiveMode]::Create)
    try {
        foreach ($file in $items) {
            $null = [System.IO.Compression.ZipFileExtensions]::CreateEntryFromFile(
                $archive, (Join-Path $PWD "$dest/$file"), "DiskLens/$file")
        }
    } finally { $archive.Dispose() }
} finally { $stream.Dispose() }
Get-FileHash $zip | Select-Object Path,Hash

if ($Installer) {
    $config = Join-Path $PWD 'release/bundle.json'
    $resources = @{
        'binaries/' = 'binaries/'
        '../release/DiskLens/THIRD-PARTY.txt' = 'THIRD-PARTY.txt'
        '../README.md' = 'README.md'
    }
    $settings = @{bundle = @{useLocalToolsDir = $true; resources = $resources}}
    $settings | ConvertTo-Json -Depth 4 | Set-Content -LiteralPath $config -Encoding ascii
    & node_modules/.bin/tauri.cmd bundle -c $config --bundles nsis --features custom-protocol --ci
    if ($LASTEXITCODE) { throw 'NSIS packaging failed' }
    $name = "DiskLens_${version}_x64-setup.exe"
    Copy-Item -LiteralPath "$build/bundle/nsis/$name" -Destination release -Force
    Get-FileHash "release/$name" | Select-Object Path,Hash
}
