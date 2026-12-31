# Replaces the icon of a program whose window loads it by name, which rcedit cannot do.
param([Parameter(Mandatory)] [string] $Exe, [Parameter(Mandatory)] [string] $Icon, [Parameter(Mandatory)] [string] $Name)
$ErrorActionPreference = 'Stop'
Add-Type -Namespace Legendar -Name Resources -MemberDefinition @'
[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern IntPtr BeginUpdateResourceW(string file, bool clear);
[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool UpdateResourceW(IntPtr h, IntPtr type, IntPtr id, ushort lang, byte[] data, int size);
[DllImport("kernel32", CharSet = CharSet.Unicode, SetLastError = true)] public static extern bool UpdateResourceW(IntPtr h, IntPtr type, string name, ushort lang, byte[] data, int size);
[DllImport("kernel32", SetLastError = true)] public static extern bool EndUpdateResourceW(IntPtr h, bool discard);
'@
function Check($ok) { if (-not $ok) { throw "cannot change the icon of ${Exe}: error $([Runtime.InteropServices.Marshal]::GetLastWin32Error())" } }
$ico = [IO.File]::ReadAllBytes((Resolve-Path $Icon))
$count = [BitConverter]::ToUInt16($ico, 4)
$english = 1033
$h = [Legendar.Resources]::BeginUpdateResourceW((Resolve-Path $Exe), $false)
Check ($h -ne [IntPtr]::Zero)
# A group in a program is the header of the .ico with ids in place of offsets.
$group = [Collections.Generic.List[byte]]::new([byte[]] $ico[0..5])
foreach ($i in 0..($count - 1)) {
    $entry = 6 + 16 * $i
    $size = [BitConverter]::ToInt32($ico, $entry + 8)
    $start = [BitConverter]::ToInt32($ico, $entry + 12)
    $id = 100 + $i
    $group.AddRange([byte[]] $ico[$entry..($entry + 11)])
    $group.AddRange([BitConverter]::GetBytes([uint16] $id))
    $image = [byte[]] $ico[$start..($start + $size - 1)]
    Check ([Legendar.Resources]::UpdateResourceW($h, [IntPtr] 3, [IntPtr] $id, $english, $image, $size))
}
Check ([Legendar.Resources]::UpdateResourceW($h, [IntPtr] 14, $Name.ToUpper(), $english, $group.ToArray(), $group.Count))
Check ([Legendar.Resources]::EndUpdateResourceW($h, $false))
