# Read-only, fixed command text embedded by Rust. No values from IPC.
$ErrorActionPreference = 'Stop'
$WarningPreference = $ProgressPreference = 'SilentlyContinue'
[Console]::OutputEncoding = [Text.UTF8Encoding]::new($false)
$isElevated = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltinRole]::Administrator)
$disks = @(Get-Disk | Sort-Object -Property @{Expression='IsBoot';Descending=$true}, Number)
$physical = @{}
Get-PhysicalDisk -ErrorAction SilentlyContinue | ForEach-Object { $physical[[string]$_.DeviceId] = $_ }
$volumes = @{}
Get-Volume -ErrorAction SilentlyContinue | Where-Object {
    $_.DriveLetter -match '^[A-Z]$' -and $_.DriveType -eq 'Fixed' -and
    $_.FileSystem -in 'NTFS', 'ReFS', 'exFAT' -and $_.HealthStatus -eq 'Healthy'
} | ForEach-Object { $volumes[[string]$_.DriveLetter] = $_ }
$partitions = @(Get-Partition -ErrorAction SilentlyContinue)
$rows = @(foreach ($d in $disks) {
    $p = $physical[[string]$d.Number]
    $media = [string]$p.MediaType
    $bus = [string]$d.BusType
    $mounted = @(foreach ($part in $partitions) {
        if ($part.DiskNumber -ne $d.Number -or $part.IsReadOnly -or $part.IsOffline -or
            $d.IsReadOnly -or $d.IsOffline -or $part.IsHidden -or $part.IsShadowCopy) { continue }
        $v = $volumes[[string]$part.DriveLetter]
        if ($v) {
            [pscustomobject]@{ letter = "$($v.DriveLetter):"; freeBytes = [uint64]$v.SizeRemaining }
        }
    })
    # Do not request additional counters from a potentially sleeping HDD.
    $c = $null
    if ($isElevated -and $p -and $media -eq 'SSD' -and !$d.IsOffline -and $bus -in 'NVMe','SATA','ATA') {
        try { $c = $p | Get-StorageReliabilityCounter } catch { $c = $null }
    }
    [pscustomobject]@{
        number = [uint32]$d.Number
        model = ([string]$d.FriendlyName).Trim()
        serial = ([string]$d.SerialNumber).Trim()
        uid = ([string]$d.UniqueId).Trim()
        size = [uint64]$d.Size
        bus = $bus
        media = $media
        offline = [bool]$d.IsOffline
        elevated = $isElevated
        health = [string]$d.HealthStatus
        volumes = $mounted
        temperature = $c.Temperature
        hours = $c.PowerOnHours
        wear = $c.Wear
        readErrors = $c.ReadErrorsUncorrected
        writeErrors = $c.WriteErrorsUncorrected
    }
})
ConvertTo-Json -InputObject $rows -Compress -Depth 4
