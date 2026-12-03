# Installs Lillignode for this Windows user, from its GitHub release:
#
#   irm https://raw.githubusercontent.com/kuma-djt/lillignode/main/scripts/install.ps1 | iex
#
# 1. Downloads the release's Windows zip and its .sha256 file.
# 2. Stops, installing nothing, unless the zip's SHA-256 matches.
# 3. Puts the program in %LOCALAPPDATA%\Lillignode and adds that folder to
#    your own PATH. No password, no admin prompt. Your agents' settings are
#    left as they are. Lillignode itself connects to nothing on the internet.
#
# $env:LILLIGNODE_VERSION = '0.4.0' installs that version instead of the latest.
# $env:LILLIGNODE_DOWNLOAD_BASE = '<address>' fetches the files from there
# instead of the GitHub release (for testing; LILLIGNODE_VERSION is then needed).
& {
  $ErrorActionPreference = 'Stop'
  $ProgressPreference = 'SilentlyContinue'
  [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

  $Repo    = 'kuma-djt/lillignode'
  $Version = $env:LILLIGNODE_VERSION
  if (-not $Version) {
    $Version = (Invoke-RestMethod "https://api.github.com/repos/$Repo/releases/latest" -Headers @{ 'User-Agent' = 'lillignode-install' }).tag_name
  }
  $Version = $Version.TrimStart('v')
  if ($Version -notmatch '^\d+\.\d+\.\d+') { throw 'Could not tell which version is the latest release. Nothing was installed.' }
  $Base = if ($env:LILLIGNODE_DOWNLOAD_BASE) { $env:LILLIGNODE_DOWNLOAD_BASE } else { "https://github.com/$Repo/releases/download/v$Version" }
  $Name = "lillignode-$Version-windows-x64"
  $File = "$Name.zip"
  $Dest = Join-Path $env:LOCALAPPDATA 'Lillignode'
  if ((Test-Path $Dest) -and -not (Test-Path (Join-Path $Dest 'lillignode.exe'))) {
    throw "$Dest is there but does not hold Lillignode. Nothing was installed; move it aside first."
  }
  $Tmp = Join-Path ([IO.Path]::GetTempPath()) ('lillignode-install-' + [Guid]::NewGuid().ToString('N'))
  New-Item -ItemType Directory -Path $Tmp | Out-Null
  try {
    Write-Host "Downloading $File"
    Invoke-WebRequest -UseBasicParsing "$Base/$File" -OutFile (Join-Path $Tmp $File)
    Invoke-WebRequest -UseBasicParsing "$Base/$File.sha256" -OutFile (Join-Path $Tmp "$File.sha256")

    $Want = ((Get-Content (Join-Path $Tmp "$File.sha256") -Raw).Trim() -split '\s+')[0].ToLower()
    $Got  = (Get-FileHash (Join-Path $Tmp $File) -Algorithm SHA256).Hash.ToLower()
    if ($Want -ne $Got) { throw "The download's SHA-256 is $Got, not $Want as its .sha256 file says. Nothing was installed." }
    Write-Host "SHA-256 matches: $Got"

    Expand-Archive (Join-Path $Tmp $File) -DestinationPath (Join-Path $Tmp 'x')
    $Top = Join-Path $Tmp "x\$Name"
    if (-not (Test-Path (Join-Path $Top 'lillignode.exe'))) { throw "The zip holds no $Name\lillignode.exe. Nothing was installed." }
    if (Test-Path $Dest) { Remove-Item -Recurse -Force $Dest }
    Move-Item $Top $Dest

    # Your user's PATH only, so no admin prompt. A new terminal sees it.
    $Path = [Environment]::GetEnvironmentVariable('Path', 'User')
    $Added = @($Path -split ';') -notcontains $Dest
    if ($Added) {
      # Added as written, so the removal line gives back your PATH exactly.
      $New = if (-not $Path) { $Dest } elseif ($Path.EndsWith(';')) { "$Path$Dest;" } else { "$Path;$Dest" }
      [Environment]::SetEnvironmentVariable('Path', $New, 'User')
    }

    Write-Host ''
    Write-Host "Installed Lillignode $($Version):"
    Write-Host "  the program, its licences and Microsoft's two terminal files  $Dest"
    if ($Added) { Write-Host "  added to your user PATH                                        $Dest" }
    Write-Host 'Open a new terminal and run: lillignode'
    Write-Host 'To remove it (your workspace and settings stay; lillignode --where shows them):'
    Write-Host '  Remove-Item -Recurse -Force "$env:LOCALAPPDATA\Lillignode"; [Environment]::SetEnvironmentVariable(''Path'', (((([Environment]::GetEnvironmentVariable(''Path'', ''User'')) -split '';'') -ne "$env:LOCALAPPDATA\Lillignode") -join '';''), ''User'')'
  } finally {
    Remove-Item -Recurse -Force $Tmp -ErrorAction SilentlyContinue
  }
}
