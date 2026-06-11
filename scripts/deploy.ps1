# Deploy the delivery escrow contract to Stellar testnet, initialize it with a
# Stellar Asset Contract, then write the public IDs into web\.env.local.
#
# Usage:
#   .\scripts\deploy.ps1
#   .\scripts\deploy.ps1 -Identity workshop -Asset native
#   .\scripts\deploy.ps1 -Asset "USDC:G..."

param(
  [string]$Identity = "workshop",
  [string]$Asset = "native"
)

$ErrorActionPreference = "Stop"
$Network = "testnet"
$Root = (Resolve-Path (Join-Path $PSScriptRoot "..")).Path
$Wasm = "target\wasm32v1-none\release\delivery_escrow.wasm"
$EnvFile = Join-Path $Root "web\.env.local"

Set-Location $Root

# 1. Ensure a funded testnet identity exists.
$keys = stellar keys ls
if ($keys -notcontains $Identity) {
  Write-Host "Creating and funding testnet identity '$Identity'..."
  stellar keys generate $Identity --network $Network --fund
}

# 2. Resolve the source account and deploy the asset's SAC.
$AdminAddress = (stellar keys address $Identity).Trim()
Write-Host "Resolving SAC for '$Asset'..."
$TokenId = (stellar contract id asset `
  --asset $Asset `
  --network $Network).Trim()
$PreviousErrorActionPreference = $ErrorActionPreference
$ErrorActionPreference = "Continue"
$AssetDeployOutput = stellar contract asset deploy `
  --asset $Asset `
  --source-account $Identity `
  --network $Network 2>&1
$AssetDeployExitCode = $LASTEXITCODE
$ErrorActionPreference = $PreviousErrorActionPreference
$AssetDeployText = $AssetDeployOutput -join [Environment]::NewLine
if ($AssetDeployExitCode -ne 0 -and $AssetDeployText -notmatch 'ExistingValue|already exists') {
  throw $AssetDeployText
}
Write-Host "Payment token contract ID: $TokenId"

# 3. Build only the delivery escrow contract.
Write-Host "Building delivery escrow contract..."
stellar contract build --package delivery-escrow

# 4. Deploy and initialize the escrow atomically.
Write-Host "Deploying escrow to $Network..."
$ContractId = (stellar contract deploy `
  --wasm $Wasm `
  --source-account $Identity `
  --network $Network `
  -- `
  --admin $AdminAddress `
  --token $TokenId).Trim()
Write-Host "Escrow contract ID: $ContractId"

# 5. Write public deployment configuration into web\.env.local.
if (Test-Path $EnvFile) {
  (Get-Content $EnvFile) |
    Where-Object {
      $_ -notmatch '^NEXT_PUBLIC_ESCROW_CONTRACT_ID=' -and
      $_ -notmatch '^NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID=' -and
      $_ -notmatch '^NEXT_PUBLIC_PAYMENT_ASSET=' -and
      $_ -notmatch '^NEXT_PUBLIC_CONTRACT_ID='
    } |
    Set-Content $EnvFile
}
Add-Content $EnvFile "NEXT_PUBLIC_ESCROW_CONTRACT_ID=$ContractId"
Add-Content $EnvFile "NEXT_PUBLIC_PAYMENT_TOKEN_CONTRACT_ID=$TokenId"
Add-Content $EnvFile "NEXT_PUBLIC_PAYMENT_ASSET=$Asset"

Write-Host ""
Write-Host "Wrote escrow and payment token configuration to web\.env.local"
Write-Host "Restart 'npm run dev' to pick up the new deployment."
