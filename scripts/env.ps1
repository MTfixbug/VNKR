$env:RUSTUP_HOME = 'D:\AI\Antigravity\tools\rust\rustup'
$env:CARGO_HOME  = 'D:\AI\Antigravity\tools\rust\cargo'

$toolsToAdd = @(
  'D:\AI\Antigravity\tools\rust\cargo\bin',
  'D:\AI\Antigravity\tools\w64devkit\bin'
)

$currentParts = $env:PATH -split ';'
foreach ($toolPath in $toolsToAdd) {
  if ($currentParts -notcontains $toolPath) {
    $env:PATH = "$toolPath;$env:PATH"
    $currentParts = $env:PATH -split ';'
  }
}
