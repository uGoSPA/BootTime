function Get-BtLatestRelease {
    <#
    .SYNOPSIS
    The latest published release of a GitHub repository.
    .OUTPUTS
    Tag, Version (the version in a v1.2.3 style tag, or $null for any other tag) and ArchiveUrl (the source zip).
    #>
    [CmdletBinding()]
    [OutputType([pscustomobject])]
    param(
        # owner/name, for example uGoSPA/BootTime.
        [Parameter(Mandatory)]
        [string]$Repository
    )

    $release = Invoke-RestMethod -Uri "https://api.github.com/repos/$Repository/releases/latest" `
        -Headers @{ Accept = 'application/vnd.github+json' } -ErrorAction Stop
    $tag = [string]$release.tag_name
    $version = $null
    if ($tag -match '^v?(\d+(?:\.\d+){1,3})$') { $version = [version]$Matches[1] }
    [pscustomobject]@{
        Tag        = $tag
        Version    = $version
        ArchiveUrl = [string]$release.zipball_url
    }
}
