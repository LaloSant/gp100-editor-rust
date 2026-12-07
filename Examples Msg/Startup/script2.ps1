function Decode-UsbMidiSysEx($inFile, $outFile) {
    $lines = Get-Content $inFile
    $buf = [System.Collections.Generic.List[string]]::new()
    $out = [System.Collections.Generic.List[string]]::new()
    $curDir = ""; $curTime = ""; $lastHex = ""; $repeat = 0

    foreach ($line in $lines) {
        $parts = $line -split "`t"
        if ($parts.Count -lt 4) { continue }
        $time = [math]::Round([double]$parts[1], 3)
        $dir  = if ($parts[2] -eq "0x03") { "HOST->GP100" } else { "GP100->HOST" }
        $raw  = $parts[3] -replace ":", ""

        for ($i = 0; $i + 8 -le $raw.Length; $i += 8) {
            $cin = [Convert]::ToInt32($raw.Substring($i, 2), 16) -band 0x0F
            $b1 = $raw.Substring($i + 2, 2)
            $b2 = $raw.Substring($i + 4, 2)
            $b3 = $raw.Substring($i + 6, 2)

            if ($buf.Count -eq 0) { $curDir = $dir; $curTime = $time }

            switch ($cin) {
                0x4 { $buf.Add($b1); $buf.Add($b2); $buf.Add($b3) }
                0x5 { $buf.Add($b1) }
                0x6 { $buf.Add($b1); $buf.Add($b2) }
                0x7 { $buf.Add($b1); $buf.Add($b2); $buf.Add($b3) }
                default { $out.Add("$time`t$dir`t[MIDI:$cin] $b1 $b2 $b3") }
            }

            if ($cin -in 0x5, 0x6, 0x7) {
                $hex = ($buf -join " ").ToUpper()
                $buf.Clear()
                if ($hex -eq $lastHex) {
                    $repeat++
                } else {
                    if ($repeat -gt 0) { $out.Add("... (repetido $repeat veces)") ; $repeat = 0 }
                    $out.Add("$curTime`t$curDir`t$hex")
                    $lastHex = $hex
                }
            }
        }
    }
    if ($repeat -gt 0) { $out.Add("... (repetido $repeat veces)") }
    $out | Out-File -Encoding utf8 $outFile
}

Decode-UsbMidiSysEx "cap1_clean.tsv" "sysex_1.txt"
Decode-UsbMidiSysEx "cap2_clean.tsv" "sysex_2.txt"
Decode-UsbMidiSysEx "cap3_clean.tsv" "sysex_3.txt"

Get-Item sysex_*.txt | Select-Object Name, Length
