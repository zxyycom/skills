#Requires -Version 7.0
# Also dot-sourced by windows-settings.ps1. A standalone invocation checks path arguments.
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

function Assert-PlainPath([string] $Path, [bool] $AllowMissing = $false) {
    $drive = [IO.Path]::GetPathRoot($Path)
    if ([IO.DriveInfo]::new($drive).DriveType -notin @('Fixed', 'Removable')) {
        throw 'Not a local Windows volume.'
    }
    $part = $drive
    $components = $Path.Substring($drive.Length).TrimEnd('\').Split('\')
    foreach ($component in $components) {
        if (-not $component) { continue }
        $part = [IO.Path]::Combine($part, $component)
        try {
            $attributes = [IO.File]::GetAttributes($part)
        } catch {
            $cause = $_.Exception.GetBaseException()
            if ($AllowMissing -and $part -eq $Path -and $cause -is [IO.FileNotFoundException]) { return }
            throw
        }
        if ($attributes -band [IO.FileAttributes]::ReparsePoint) { throw "Reparse point rejected: $part" }
    }
}

if ($args.Count -gt 0) {
    try {
        foreach ($name in $args) { Assert-PlainPath $name }
    } catch {
        $cause = $_.Exception.GetBaseException()
        $bytes = [Text.Encoding]::UTF8.GetBytes(('RR_PATH 0x{0:X8} {1}' -f $cause.HResult, $cause.Message))
        [Console]::OpenStandardError().Write($bytes, 0, $bytes.Length)
        exit 1
    }
}
