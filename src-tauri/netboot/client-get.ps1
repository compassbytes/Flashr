# The Flashr Client comes along with a new Windows. True = it is there. It only takes orders from the FlashrNet with this public key
function Client {
  if (Test-Path "$env:ProgramFiles\Flashr Client\Flashr-Client.exe") { return $true }
  $exe = "$env:SystemRoot\Temp\flashr-client.exe"
  try {
    Invoke-WebRequest "http://$Server/client/get.exe" -OutFile $exe -UseBasicParsing -TimeoutSec 120
    if ((Get-FileHash $exe).Hash -ne "@SHA@") { throw "the file is not the right one" }
    $p = Start-Process $exe "--client-install @HOME@" -Wait -PassThru -WindowStyle Hidden
    if ($p.ExitCode) { throw "the installation stopped with $($p.ExitCode)" }
    Say "the Flashr Client is installed, this PC is waiting in the Updater"; return $true
  } catch { if (-not $script:clientTold) { $script:clientTold = 1; Say "no Flashr Client yet: $($_.Exception.Message)" }; return $false }
  finally { Remove-Item $exe -Force -ErrorAction SilentlyContinue }
}
