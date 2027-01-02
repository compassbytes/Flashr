# Tells FlashrNet that this laptop has its new Windows. Without Autopilot: the file that gives it to an organization goes first. True = told
function Ready {
  if ($script:readyTold) { return $true }
  try {
    if ("@FREE@" -eq "yes") { Remove-Item "$env:SystemRoot\Provisioning\Autopilot\AutopilotConfigurationFile.json" -Force -ErrorAction SilentlyContinue }
    [void](Invoke-WebRequest "http://$Server/again/@TOKEN@" -UseBasicParsing -TimeoutSec 10); $script:readyTold = $true; return $true
  } catch { return ("$($_.Exception.Response.StatusCode.value__)" -eq "404") }
}
