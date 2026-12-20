function ConvertFrom-BtEventData {
    <#
    .SYNOPSIS
    Returns the named <Data> values of an event record as a hashtable (name -> text).
    #>
    [CmdletBinding()]
    [OutputType([hashtable])]
    param(
        [Parameter(Mandatory)]
        [object]$EventRecord
    )

    $data = @{}
    $xml = [xml]$EventRecord.ToXml()
    foreach ($node in $xml.GetElementsByTagName('Data')) {
        $name = $node.GetAttribute('Name')
        if ($name) { $data[$name] = $node.InnerText }
    }
    $data
}
