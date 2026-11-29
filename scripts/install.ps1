# Installs Lillignode for this Windows user, from its GitHub release:
#
#   irm https://raw.githubusercontent.com/kuma-djt/lillignode/main/scripts/install.ps1 | iex
#
# What it does, and nothing else:
#   1. Reads the latest release of kuma-djt/lillignode from GitHub (or the
#      version you name), and downloads its Windows zip and the zip's
#      .sha256 file.
#   2. Refuses to go on unless the zip's SHA-256 is the one in that file.
#   3. Unpacks it into %LOCALAPPDATA%\Programs\Lillignode (no administrator).
#   4. Adds that folder to your own PATH, if it is not there yet, and says so.
# It asks for no key and sends nothing about you. Lillignode itself makes no
# connection to the internet (docs/network-calls.md).
#
# To use a zip you already have, without the internet:
#   .\install.ps1 -From C:\path\lillignode-0.4.0-windows-x64.zip
# (its .sha256 file must sit beside it).
param(
    [string]$Version = 'latest',
    [string]$From,
    [string]$To = (Join-Path $env:LOCALAPPDATA 'Programs\Lillignode'),
    [switch]$NoPath
)
$ErrorActionPreference = 'Stop'
$repo = 'kuma-djt/lillignode'
$work = Join-Path ([IO.Path]::GetTempPath()) ("lillignode-install-" + [guid]::NewGuid().ToString('N'))
New-Item -ItemType Directory -Force $work | Out-Null
try {
    if ($From) {
        $zip = (Resolve-Path $From).Path
        $sumFile = "$zip.sha256"
        if (-not (Test-Path $sumFile)) { throw "No $sumFile beside the zip. Nothing was installed." }
    } else {
        $api = if ($Version -eq 'latest') { "https://api.github.com/repos/$repo/releases/latest" } else { "https://api.github.com/repos/$repo/releases/tags/v$($Version.TrimStart('v'))" }
        $release = Invoke-RestMethod -Uri $api -Headers @{ 'User-Agent' = 'lillignode-install' }
        $asset = $release.assets | Where-Object { $_.name -like 'lillignode-*-windows-x64.zip' } | Select-Object -First 1
        $sumAsset = $release.assets | Where-Object { $_.name -eq "$($asset.name).sha256" } | Select-Object -First 1
        if (-not $asset -or -not $sumAsset) { throw "Release $($release.tag_name) has no Windows zip with its .sha256. Nothing was installed." }
        $zip = Join-Path $work $asset.name
        $sumFile = "$zip.sha256"
        Write-Host "Downloading $($asset.name) ($($release.tag_name)) from GitHub..."
        Invoke-WebRequest -Uri $asset.browser_download_url -OutFile $zip -UseBasicParsing
        Invoke-WebRequest -Uri $sumAsset.browser_download_url -OutFile $sumFile -UseBasicParsing
    }
    $want = ((Get-Content $sumFile -Raw).Trim() -split '\s+')[0].ToLower()
    $have = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
    if ($want -ne $have) { throw "The zip's SHA-256 is $have, not $want as its .sha256 says. Nothing was installed." }
    Write-Host "SHA-256 matches: $have"
    $unpacked = Join-Path $work 'unpacked'
    Expand-Archive -Path $zip -DestinationPath $unpacked -Force
    $exe = Get-ChildItem $unpacked -Recurse -Filter 'lillignode.exe' | Select-Object -First 1
    if (-not $exe) { throw "The zip holds no lillignode.exe. Nothing was installed." }
    New-Item -ItemType Directory -Force $To | Out-Null
    Copy-Item -Path (Join-Path $exe.DirectoryName '*') -Destination $To -Recurse -Force
    Write-Host "Installed into $To"
    if (-not $NoPath) {
        $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
        $parts = @($userPath -split ';' | Where-Object { $_ })
        if ($parts -notcontains $To) {
            [Environment]::SetEnvironmentVariable('Path', (($parts + $To) -join ';'), 'User')
            Write-Host "Added $To to your PATH. Open a new terminal, then type: lillignode"
        } else {
            Write-Host "Already on your PATH. Type: lillignode"
        }
    }
} finally {
    Remove-Item -Recurse -Force $work -ErrorAction SilentlyContinue
}
