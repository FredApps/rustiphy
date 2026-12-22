<#
function Hidden { }
#>
. "$PSScriptRoot/lib/common.ps1"

function Get-Thing {
    param([string]$Name)
    if ($Name) {
        Write-Output "} function Fake {"
    }
    Format-Thing $Name
}

function Format-Thing($Value) {
    return "$Value"
}

class Widget {
    [string]$Name
    [void] Draw([int]$x) {
        Get-Thing $this.Name
    }
}

enum Color { Red; Green }
