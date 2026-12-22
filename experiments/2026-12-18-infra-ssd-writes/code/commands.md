# Commands used to find the SSD writer (not committed)

Source: session transcript 4a81ad7f-9073-40bc-a519-02e939b02a63.jsonl, assistant messages
2026-12-18 18:34–2026-12-19 01:29 UTC. The user ran the `sudo` ones in their own terminal.

## Mac: top disk writers (needs sudo; the user ran this with training stopped)

```bash
sudo fs_usage -w -f diskio -t 30 | awk '{print $NF}' | sort | uniq -c | sort -nr | head -15
```

## Mac: top writers in MB over 60 s (proposed for a run with one job; not needed in the end)

```bash
sudo fs_usage -w -f diskio -t 60 | perl -ne 'if (/Write/ && /B=0x([0-9a-f]+)/) { @f=split; $p=$f[-1]; $p =~ s/\.\d+$//; $s{$p}+=hex($1) } END { printf "%8.1f MB %s\n", $s{$_}/1e6, $_ for (sort { $s{$b} <=> $s{$a} } keys %s)[0..14] }'
```

## PC (PowerShell): per-process write rate, first pass (includes network and pipe traffic)

```powershell
Get-Counter '\Process(*)\IO Write Bytes/sec' -SampleInterval 5 -MaxSamples 6 | ForEach-Object { $_.CounterSamples } | Group-Object InstanceName | ForEach-Object { [pscustomobject]@{Process=$_.Name; MBps=[math]::Round(($_.Group | Measure-Object CookedValue -Average).Average/1MB,1)} } | Sort-Object MBps -Descending | Select-Object -First 12
```

## PC (Administrator PowerShell): SSD wear

```powershell
Get-PhysicalDisk | Get-StorageReliabilityCounter | Select-Object DeviceId, Wear, Temperature, PowerOnHours
```

The Mac-side rate measurements (44 MB/s → 1 MB/s) were made by the session itself while `bridge-draft` ran alone.
The exact sampling command is not in the recovered excerpts; it was likely `iostat` or `ioreg` disk counters.
