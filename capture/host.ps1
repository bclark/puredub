$ErrorActionPreference = 'Stop'
[Console]::InputEncoding = [System.Text.UTF8Encoding]::new($false)
[Console]::OutputEncoding = [System.Text.UTF8Encoding]::new($false)
try {
    $audio = Join-Path $PSScriptRoot 'NAudio.dll'
    Add-Type -Path $audio
    $refs = @('System.dll','System.Core.dll','System.Xml.dll','System.Runtime.Serialization.dll',$audio)
    Add-Type -Path (Join-Path $PSScriptRoot 'Capture.cs') -ReferencedAssemblies $refs
    [PureDubInput]::Run()
} catch {
    @{kind='error';message=$_.Exception.Message} | ConvertTo-Json -Compress | Write-Output
    exit 1
}
