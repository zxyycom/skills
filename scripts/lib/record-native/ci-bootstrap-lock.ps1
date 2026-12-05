#Requires -Version 7.0
param([Parameter(Mandatory)][string] $Binary)
Set-StrictMode -Version Latest
$ErrorActionPreference = 'Stop'

$handle = [IO.File]::Open($Binary, 'Open', 'Read', 'Read')
try {
    [Console]::Out.WriteLine('READY')
    [Console]::Out.Flush()
    [void][Console]::In.ReadLine()
} finally {
    $handle.Dispose()
}
