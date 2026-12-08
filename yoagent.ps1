#usage: yoagent [-Model qwen3-8b] [-ApiUrl http://localhost:1234/v1] [-Config .\lmstudio.toml] [-- extra cli args]
# Launch from any directory: the bin\yoagent.cmd shim calls this script with
# the checkout path (YOAGENT_HOME), and the agent runs in the caller's cwd.
# Keep this file ASCII-only: Windows PowerShell 5.1 decodes BOM-less .ps1
# files with the system ANSI codepage, which corrupts non-ASCII source.
param(
    [string]$Model  = "",
    [string]$ApiUrl = "",
    [string]$Config = ""
)

$ErrorActionPreference = "Stop"
$root = $PSScriptRoot
if (-not $Config) { $Config = Join-Path $root "lmstudio.toml" }

# Minimal TOML reader: [section] headers and key = "value" lines only,
# which is all lmstudio.toml uses. The file is UTF-8 (comments included).
function Read-TomlSimple([string]$Path) {
    $cfg = @{}
    $section = ""
    foreach ($raw in Get-Content -LiteralPath $Path -Encoding UTF8) {
        $line = $raw.Trim()
        if ($line -eq "" -or $line.StartsWith("#")) { continue }
        if ($line -match '^\[(.+)\]$') { $section = $Matches[1].Trim(); continue }
        if ($line -match '^([^=]+)=(.*)$') {
            $key = $Matches[1].Trim()
            $val = $Matches[2].Trim()
            $val = ($val -replace '\s+#.*$', '')
            if ($val.Length -ge 2 -and (($val.StartsWith('"') -and $val.EndsWith('"')) -or ($val.StartsWith("'") -and $val.EndsWith("'")))) {
                $val = $val.Substring(1, $val.Length - 2)
            }
            $full = if ($section) { "$section.$key" } else { $key }
            $cfg[$full] = $val
        }
    }
    return $cfg
}

$cfg = @{}
if (Test-Path -LiteralPath $Config) {
    $cfg = Read-TomlSimple $Config
} else {
    Write-Host "Warning: config file not found: $Config (using built-in defaults)." -ForegroundColor Yellow
}

if (-not $Model)  { if ($cfg.ContainsKey('model.id'))       { $Model  = $cfg['model.id'] }       else { $Model  = 'qwen3-8b' } }
if (-not $ApiUrl) { if ($cfg.ContainsKey('server.api_url')) { $ApiUrl = $cfg['server.api_url'] } else { $ApiUrl = 'http://localhost:1234/v1' } }

# The CLI's shell/list/search tools need GNU bash/find/grep. Put Git for
# Windows first on PATH so system32\bash.exe (the WSL launcher) and the DOS
# find.exe don't shadow them.
foreach ($dir in @("C:\Program Files\Git\bin", "C:\Program Files\Git\usr\bin")) {
    if (Test-Path -LiteralPath $dir) { $env:PATH = "$dir;$env:PATH" }
}

# Enable the CLI's web_search tool when a local SearXNG instance answers.
# Set SEARXNG_URL yourself to point at another instance; leave it unset (and
# stop the local service) to keep the CLI tools local-only. See LMSTUDIO.md.
if (-not $env:SEARXNG_URL) {
    try {
        Invoke-WebRequest "http://127.0.0.1:8080/config" -UseBasicParsing -TimeoutSec 2 | Out-Null
        $env:SEARXNG_URL = "http://127.0.0.1:8080"
    } catch {
        # No local SearXNG: web_search stays off.
    }
}

$exe = Join-Path $root "target\debug\examples\cli.exe"
if (-not (Test-Path -LiteralPath $exe)) {
    Write-Host "First run: building the yoagent CLI example..." -ForegroundColor Cyan
    # --manifest-path: the script may be launched from any directory.
    & "$env:USERPROFILE\.cargo\bin\cargo.exe" build --manifest-path (Join-Path $root "Cargo.toml") --example cli
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# Warn early if LM Studio is not serving instead of failing inside the REPL.
try {
    Invoke-RestMethod "$ApiUrl/models" -TimeoutSec 3 | Out-Null
} catch {
    Write-Host "Warning: cannot reach LM Studio at $ApiUrl." -ForegroundColor Yellow
    Write-Host "Load $Model in LM Studio and start the server (Developer -> Start Server)." -ForegroundColor Yellow
}

$cliArgs = @("--api-url", $ApiUrl, "--model", $Model)
if ($cfg.ContainsKey('cli.skills') -and $cfg['cli.skills']) {
    $skillsPath = $cfg['cli.skills']
    if (-not [System.IO.Path]::IsPathRooted($skillsPath)) {
        $skillsPath = Join-Path $root $skillsPath
    }
    $cliArgs += @("--skills", $skillsPath)
}
if ($args) { $cliArgs += $args }

& $exe @cliArgs
