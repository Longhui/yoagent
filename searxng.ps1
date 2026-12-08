#usage: searxng [start|stop|restart|status|logs]
# Manage the local SearXNG container that backs yoagent's web_search tool.
# `start` is idempotent: it creates the config, the container (if missing),
# starts it, and waits until the JSON API answers.
# Keep this file ASCII-only: Windows PowerShell 5.1 decodes BOM-less .ps1
# files with the system ANSI codepage, which corrupts non-ASCII source.
param(
    [ValidateSet('start', 'stop', 'restart', 'status', 'logs')]
    [string]$Command = 'start'
)

$ErrorActionPreference = 'Stop'

$name = 'yoagent-searxng'
$port = 8080
$image = 'searxng/searxng:latest'
$url = "http://127.0.0.1:$port"
$settingsDir = Join-Path $env:LOCALAPPDATA 'yoagent-searxng'
$settingsFile = Join-Path $settingsDir 'settings.yml'

function Require-Docker {
    if (-not (Get-Command docker -ErrorAction SilentlyContinue)) {
        Write-Host "docker not found on PATH. Install Docker Desktop and start it." -ForegroundColor Red
        exit 1
    }
    & docker info *> $null
    if ($LASTEXITCODE -ne 0) {
        Write-Host "Docker is not running. Start Docker Desktop first." -ForegroundColor Red
        exit 1
    }
}

function Test-ContainerExists {
    & docker inspect $name *> $null
    return ($LASTEXITCODE -eq 0)
}

function Test-ContainerRunning {
    if (-not (Test-ContainerExists)) { return $false }
    $state = & docker inspect -f '{{.State.Running}}' $name 2>$null
    return ($state -eq 'true')
}

function Write-DefaultSettings {
    if (Test-Path -LiteralPath $settingsFile) { return }
    New-Item -ItemType Directory -Force $settingsDir | Out-Null
    $yaml = @'
# Local SearXNG for yoagent's web_search tool (mounted at /etc/searxng).
use_default_settings: true

general:
  instance_name: "yoagent-searxng"

server:
  # Local development only. Replace if you ever expose the instance.
  secret_key: "6f0c1a9d8e3b47c2a5d1f0e9b8c7a6d5e4f3a2b1c0d9e8f7a6b5c4d3e2f1a0b9"
  # The limiter answers API clients with 429s; not needed on loopback.
  limiter: false
  image_proxy: false

search:
  safe_search: 1
  # `json` is what the AgentTool calls; without it SearXNG only serves HTML.
  formats:
    - html
    - json
'@
    [System.IO.File]::WriteAllText($settingsFile, $yaml, (New-Object System.Text.UTF8Encoding $false))
    Write-Host "Created $settingsFile"
}

function Wait-Ready([int]$TimeoutSeconds) {
    $deadline = (Get-Date).AddSeconds($TimeoutSeconds)
    while ((Get-Date) -lt $deadline) {
        try {
            Invoke-WebRequest "$url/config" -UseBasicParsing -TimeoutSec 2 | Out-Null
            return $true
        } catch {
            Start-Sleep -Milliseconds 500
        }
    }
    return $false
}

function Start-Searxng {
    Require-Docker
    Write-DefaultSettings

    if (-not (Test-ContainerExists)) {
        & docker image inspect $image *> $null
        if ($LASTEXITCODE -ne 0) {
            Write-Host "Pulling $image ..."
            & docker pull $image
            if ($LASTEXITCODE -ne 0) {
                Write-Host "Pull failed. If this is the credential-helper error, run it once from an interactive terminal." -ForegroundColor Red
                exit 1
            }
        }
        & docker run -d --name $name --restart unless-stopped `
            -p "127.0.0.1:${port}:8080" -v "${settingsDir}:/etc/searxng" $image | Out-Null
        if ($LASTEXITCODE -ne 0) {
            Write-Host "Could not create the container (is port $port free?)." -ForegroundColor Red
            exit 1
        }
        Write-Host "Created container $name."
    } elseif (-not (Test-ContainerRunning)) {
        & docker start $name | Out-Null
        Write-Host "Started container $name."
    } else {
        Write-Host "SearXNG is already running."
    }

    if (Wait-Ready 60) {
        Write-Host "SearXNG ready at $url" -ForegroundColor Green
        Write-Host "yoagent picks this up automatically (SEARXNG_URL is optional)."
    } else {
        Write-Host "SearXNG did not answer within 60s. Check: docker logs --tail 50 $name" -ForegroundColor Yellow
        exit 1
    }
}

switch ($Command) {
    'start' { Start-Searxng }
    'stop' {
        Require-Docker
        if (Test-ContainerExists) {
            & docker stop $name | Out-Null
            Write-Host "Stopped $name."
        } else {
            Write-Host "No container named $name."
        }
    }
    'restart' {
        Require-Docker
        if (Test-ContainerExists) {
            & docker restart $name | Out-Null
            if (Wait-Ready 60) { Write-Host "SearXNG ready at $url" -ForegroundColor Green }
            else { Write-Host "SearXNG did not answer within 60s." -ForegroundColor Yellow; exit 1 }
        } else {
            Start-Searxng
        }
    }
    'status' {
        Require-Docker
        if (-not (Test-ContainerExists)) {
            Write-Host "not created (run: searxng start)"
            exit 0
        }
        & docker ps -a --filter "name=$name" --format "{{.Names}}  {{.Status}}  {{.Ports}}"
        if (Test-ContainerRunning) {
            if (Wait-Ready 5) { Write-Host "reachable at $url" -ForegroundColor Green }
            else { Write-Host "running, but not reachable yet" -ForegroundColor Yellow }
        }
    }
    'logs' {
        Require-Docker
        & docker logs --tail 100 $name
    }
}
