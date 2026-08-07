param([Parameter(Mandatory = $true)][string]$InventoryPath)

$ErrorActionPreference = "Stop"
$resolvedInput = (Resolve-Path -LiteralPath $InventoryPath).Path
$inputJson = Get-Content -LiteralPath $resolvedInput -Raw | ConvertFrom-Json
if ($null -ne $inputJson.inventoryPath) {
  $resolvedInput = (Resolve-Path -LiteralPath $inputJson.inventoryPath).Path
  $inputJson = Get-Content -LiteralPath $resolvedInput -Raw | ConvertFrom-Json
}
if ($inputJson.schemaVersion -ne 1 -or $inputJson.variant -ne "base") { throw "invalid_release_inventory" }

foreach ($required in @("installerPath", "moduleGraph", "resourceInventory", "pnpmLock", "cargoLock")) {
  if (-not (Test-Path -LiteralPath $inputJson.$required -PathType Leaf)) { throw "missing_release_input:$required" }
}

$resources = Get-Content -LiteralPath $inputJson.resourceInventory -Raw | ConvertFrom-Json
$modules = Get-Content -LiteralPath $inputJson.moduleGraph -Raw | ConvertFrom-Json
$forbiddenResource = $resources | Where-Object { $_.path -match "(?i)(ocr|\.map$|\.env|sqlite|backup|corpus|fixture)" }
$forbiddenModule = $modules.modules | Where-Object { $_ -match "(?i)(paddleocr|opencv-js|onnxruntime|features/ocr/runtime/real|input\.worker)" }
if ($forbiddenResource) { throw "forbidden_release_resource:$($forbiddenResource.path -join ',')" }
if ($forbiddenModule) { throw "forbidden_release_module:$($forbiddenModule -join ',')" }

$installer = (Resolve-Path -LiteralPath $inputJson.installerPath).Path
$hash = (Get-FileHash -LiteralPath $installer -Algorithm SHA256).Hash.ToLowerInvariant()
$result = @{
  schemaVersion = 1
  auditedAt = (Get-Date).ToString("o")
  variant = "base"
  installerPath = $installer
  installerBytes = (Get-Item -LiteralPath $installer).Length
  installerSha256 = $hash
  ocrResourcesAbsent = $true
  lockfilesPresent = $true
}
$output = Join-Path $inputJson.buildRoot "release-audit.json"
[IO.File]::WriteAllText($output, ($result | ConvertTo-Json -Depth 5), [Text.UTF8Encoding]::new($false))
Write-Output $output
