$tshark = 'C:\Program Files\Wireshark\tshark.exe'

$cleanArgs = @(
    "--disable-protocol", "usbaudio",
    "-Y", "usb.device_address == 5 && (usb.endpoint_address == 0x03 || usb.endpoint_address == 0x83) && usb.capdata",
    "-T", "fields",
    "-E", "separator=`t",
    "-e", "frame.number",
    "-e", "frame.time_relative",
    "-e", "usb.endpoint_address",
    "-e", "usb.capdata"
)

& $tshark -r WireShark_1.pcapng @cleanArgs | Out-File -Encoding utf8 cap1_clean.tsv
& $tshark -r WireShark_2.pcapng @cleanArgs | Out-File -Encoding utf8 cap2_clean.tsv
& $tshark -r WireShark_3.pcapng @cleanArgs | Out-File -Encoding utf8 cap3_clean.tsv

Get-Item cap*_clean.tsv | Select-Object Name, Length
