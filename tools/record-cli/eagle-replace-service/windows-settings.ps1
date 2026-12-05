#Requires -Version 7.0
[CmdletBinding(SupportsShouldProcess)]
param(
    [Parameter(Mandatory = $true)][ValidateSet('read', 'write')][string] $Action,
    [Parameter(Mandatory = $true)][string] $LocalAppData
)

Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

# Keep PowerShell's invocation context and the snapshot bytes out of diagnostics.
$cleanupFailed = $false
trap {
    $cause = $_.Exception.GetBaseException()
    $message = $cause.Message
    if ($cleanupFailed) { $message += ' Unable to remove unpublished private settings snapshot.' }
    $diagnostic = @{code = ('0x{0:X8}' -f $cause.HResult); message = $message} | ConvertTo-Json -Compress
    $bytes = [Text.Encoding]::UTF8.GetBytes($diagnostic)
    [Console]::OpenStandardError().Write($bytes, 0, $bytes.Length)
    exit 1
}

. (Join-Path $PSScriptRoot 'windows-path.ps1')
$UserSid = [Security.Principal.WindowsIdentity]::GetCurrent().User
$SystemSid = [Security.Principal.SecurityIdentifier]::new('S-1-5-18')
$Principals = @($UserSid, $SystemSid)
if ($UserSid -eq $SystemSid) { $Principals = @($SystemSid) }

function New-PrivateAcl([bool] $Directory) {
    if ($Directory) { $acl = [Security.AccessControl.DirectorySecurity]::new() }
    else { $acl = [Security.AccessControl.FileSecurity]::new() }
    $acl.SetOwner($UserSid)
    $acl.SetAccessRuleProtection($true, $false)
    foreach ($sid in $Principals) {
        $acl.AddAccessRule([Security.AccessControl.FileSystemAccessRule]::new($sid, 'FullControl', 'Allow'))
    }
    return $acl
}

function Assert-PrivateAcl($Info) {
    $sidType = [Security.Principal.SecurityIdentifier]
    $sections = [Security.AccessControl.AccessControlSections]'Access, Owner'
    $acl = [IO.FileSystemAclExtensions]::GetAccessControl($Info, $sections)
    $rules = $acl.GetAccessRules($true, $true, $sidType)
    if ($acl.GetOwner($sidType) -ne $UserSid -or -not $acl.AreAccessRulesProtected -or $rules.Count -ne $Principals.Count) {
        throw "Settings ACL is not private: $($Info.FullName)"
    }
    foreach ($sid in $Principals) {
        $matching = @($rules | Where-Object {
            $_.IdentityReference -eq $sid -and -not $_.IsInherited -and
            $_.FileSystemRights -eq 'FullControl' -and $_.AccessControlType -eq 'Allow' -and
            $_.InheritanceFlags -eq 'None' -and $_.PropagationFlags -eq 'None'
        })
        if ($matching.Count -ne 1) { throw "Settings ACL is not private: $($Info.FullName)" }
    }
}

function Get-PlainAttributes([string] $Name) {
    Assert-PlainPath $Name $true
    try { return [IO.File]::GetAttributes($Name) }
    catch {
        if ($_.Exception.GetBaseException() -isnot [IO.FileNotFoundException]) { throw }
        return $null
    }
}

Assert-PlainPath $LocalAppData
$parent = Join-Path $LocalAppData 'resource-records'
$folder = Join-Path $parent 'eagle-replace-http'
$settings = Join-Path $folder 'settings.json'
if ($Action -eq 'write' -and -not $PSCmdlet.ShouldProcess($settings, 'Publish private settings snapshot')) { return }

$parentAttrs = Get-PlainAttributes $parent
if ($null -eq $parentAttrs) {
    if ($Action -eq 'read') { return }
    [void][IO.Directory]::CreateDirectory($parent)
    Assert-PlainPath $parent
}
$folderAttrs = Get-PlainAttributes $folder
if ($null -eq $folderAttrs) {
    if ($Action -eq 'read') { return }
    [IO.FileSystemAclExtensions]::Create([IO.DirectoryInfo]::new($folder), (New-PrivateAcl $true))
    Assert-PlainPath $folder
}
Assert-PrivateAcl ([IO.DirectoryInfo]::new($folder))

$existing = Get-PlainAttributes $settings
if ($null -ne $existing) {
    if ($existing -band [IO.FileAttributes]::Directory) { throw "Settings is not a file: $settings" }
    Assert-PrivateAcl ([IO.FileInfo]::new($settings))
}
if ($Action -eq 'read') {
    if ($null -eq $existing) { return }
    $inputFile = [IO.File]::Open($settings, 'Open', 'Read', 'Read, Delete')
    try {
        if ($inputFile.Length -lt 1 -or $inputFile.Length -gt 65536) { throw "Settings size is invalid: $settings" }
        $inputFile.CopyTo([Console]::OpenStandardOutput())
    } finally { $inputFile.Dispose() }
    return
}

# Create with the final ACL before copying credentials, then publish on the same volume.
$temporary = Join-Path $folder ([Guid]::NewGuid().ToString('N') + '.tmp')
$ownedTemp = $false
try {
    $outputFile = [IO.FileSystemAclExtensions]::Create([IO.FileInfo]::new($temporary), 'CreateNew', 'Write', 'None', 4096, 'None', (New-PrivateAcl $false))
    $ownedTemp = $true
    try {
        $stream = [Console]::OpenStandardInput()
        $buffer = [byte[]]::new(4096)
        while (($count = $stream.Read($buffer, 0, $buffer.Length)) -gt 0) {
            if ($outputFile.Length + $count -gt 65536) { throw 'Settings size is invalid.' }
            $outputFile.Write($buffer, 0, $count)
        }
        if ($outputFile.Length -eq 0) { throw 'Settings size is invalid.' }
        $outputFile.Flush($true)
    } finally { $outputFile.Dispose() }
    Assert-PlainPath $temporary
    Assert-PrivateAcl ([IO.FileInfo]::new($temporary))
    if ($null -eq $existing) { [IO.File]::Move($temporary, $settings) }
    else { [IO.File]::Replace($temporary, $settings, [NullString]::Value) }
} catch {
    if ($ownedTemp) {
        try { [IO.File]::Delete($temporary) }
        catch { $cleanupFailed = $true }
    }
    throw
}
