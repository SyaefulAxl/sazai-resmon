using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Threading;

namespace ResourceMonitoring
{
    static class WindowsTelemetryTests
    {
        static void Require(bool pass, string name)
        {
            if (!pass) throw new Exception(name);
        }

        static string TemperatureJson(long epoch, string rows)
        {
            return "{\"epoch\":" + epoch.ToString(CultureInfo.InvariantCulture)
                + ",\"avg\":57.6,\"sensor\":[" + rows + "]}";
        }

        static string Sensor(string kind, string name, double value)
        {
            return "{\"kind\":\"" + kind + "\",\"name\":\"" + name + "\",\"c\":" + value.ToString(CultureInfo.InvariantCulture) + "}";
        }

        static void TemperatureAndLegacyCache()
        {
            string package = Sensor("cpu", "CPU · CPU Package ⚑", 95);
            string rows = Sensor("cpu", "CPU · Core Max", 96)
                + "," + Sensor("cpu", "CPU · Core 1 Distance to TjMax", 5)
                + "," + Sensor("cpu", "CPU · Core 2 Distance to Tj Max", 2)
                + "," + Sensor("storage", "NVMe · Composite", 65)
                + "," + Sensor("kipas", "Rear Fan", 2400)
                + "," + Sensor("daya", "CPU Package", 145)
                + ",{\"kind\":\"cpu\",\"name\":\"CPU Package\",\"c\":\"unreadable\"}";
            DateTime now = DateTime.UtcNow;
            TemperatureSample sample = TemperatureSample.FromJson(TemperatureJson(now.Ticks, package + "," + rows));
            Require(sample.Cpu.Value == 95 && sample.Cpu.Label == "CPU Package", "CPU Package must win when present");
            Require(sample.Temperatures.Count == 3 && Math.Abs(sample.Average.Value - 256.0 / 3) < .001,
                "Average excludes legacy headroom, fans and watts");
            Require(sample.Auxiliary.Select(x => x.Value).SequenceEqual(new double[] { 2400, 145 }), "RPM and watts retain native units");
            Require(TemperatureSample.FromJson(TemperatureJson(now.Ticks, rows)).Cpu.Value == 96, "Use the hottest valid CPU core");
            sample = TemperatureSample.FromJson(TemperatureJson(now.Ticks,
                Sensor("gpuintel", "GPU", 94) + "," + Sensor("cpu", "CPU Proximity", 65)));
            Require(sample.Cpu == null && sample.Max == 94, "Do not substitute another component for missing CPU");
            sample = TemperatureSample.FromJson(TemperatureJson(now.Ticks, Sensor("kipas", "Rear Fan", 0)));
            Require(sample.Cpu == null && !sample.Average.HasValue && sample.Auxiliary.Count == 1, "Valid heartbeat with auxiliary sensors only");

            string file = Path.GetTempFileName();
            try
            {
                File.WriteAllText(file, TemperatureJson(now.AddMinutes(-2).Ticks, package));
                Require(TemperatureSample.Read(file, now) == null, "Reject stale epoch even if the file was touched");
                File.WriteAllText(file, TemperatureJson(now.Ticks, ""));
                Require(TemperatureSample.Read(file, now) != null, "An empty sensor list is still a fresh heartbeat");
                File.SetLastWriteTimeUtc(file, now.AddMinutes(-2));
                Require(TemperatureSample.Read(file, now) == null, "Reject stale file timestamp");
            }
            finally { File.Delete(file); }
        }

        static Dictionary<ulong, NetworkCounter> Traffic(ulong id, ulong rx, ulong tx, bool up = true)
        {
            return new Dictionary<ulong, NetworkCounter> { { id, new NetworkCounter { Received = rx, Sent = tx, Up = up } } };
        }

        static void NetworkGapsAndResets()
        {
            var network = new NetworkTotals();
            network.Update(Traffic(1, 900000000, 450000000), 0);
            Require(!network.HasRate && network.HasCounters, "First sample is a baseline");
            network.Update(Traffic(1, 900000100, 450000050), 1);
            Require(network.HasRate && network.Download == 100 && network.Upload == 50, "Per-adapter rates");
            network.Update(null, 2);
            Require(!network.HasRate && !network.HasCounters, "No rate on failed read");
            network.Update(Traffic(1, 910000000, 461000000), 3);
            Require(!network.HasRate && network.SessionDownload == 100, "Resume after failed read without a burst");
            network.Update(Traffic(2, 71000000, 212000000), 4);
            Require(!network.HasRate && network.SessionDownload == 100, "New adapter starts from a new baseline");
            network.Update(Traffic(2, 2, 5), 5);
            Require(!network.HasRate && network.PeakDownload == 100, "A reset does not change the peak");
            network.Update(Traffic(2, 2, 5, false), 6);
            network.Update(Traffic(2, 500002, 400005), 7);
            Require(!network.HasRate && network.SessionUpload == 50, "Reconnect primes the same adapter");
            network.Update(Traffic(2, 500012, 400025), 8);
            Require(network.HasRate && network.Download == 10 && network.Upload == 20, "First good sample after reconnect");
            network.Update(Traffic(2, 50001200, 40002500), 65);
            Require(!network.HasRate && network.SessionDownload == 110, "Sleep/stall resets the rate baseline");
        }

        static void PressureAndRecovery()
        {
            var alert = new SustainedAlert(3, 2, 2.5);
            Require(!alert.Update(0, true, false) && !alert.Update(1, true, false), "Brief load doesn't notify");
            Require(!alert.Update(4, true, false) && !alert.Update(5, true, false), "Gap breaks the sustained window");
            Require(!alert.Update(6, true, false) && alert.Update(7, true, false), "Sustained load alerts once");
            Require(!alert.Update(8, true, false) && alert.Active, "No repeat during episode");
            Require(!alert.Update(9, null, null) && alert.Active, "Missing sample doesn't imply recovery");
            alert.Update(10, false, true);
            alert.Update(11, false, true);
            alert.Update(12, false, true);
            Require(!alert.Active, "Recovery rearms alert");

            const ulong gib = 1UL << 30;
            var memory = new MemorySample { PhysicalTotal = 32 * gib, Available = 1 * gib, Commit = 40 * gib, CommitLimit = 64 * gib };
            Require(!memory.UnderPressure, "High occupancy alone is not a paging alert");
            memory.PageReads = 50;
            Require(memory.UnderPressure, "Low RAM with paging");
            memory.Available = 8 * gib;
            memory.Commit = 62 * gib;
            Require(memory.UnderPressure, "Nearly exhausted system-wide commit");

            var volume = new VolumeSample { Total = 951L << 30, Free = 44L << 30 };
            Require(volume.Low && !volume.Recovered, "Warn for 44 GiB at under 5 percent");
            volume.Free = 60L << 30;
            Require(!volume.Low && volume.Recovered, "Do not warn with sufficient absolute free space");
            volume.Total = 250L << 30;
            volume.Free = 10L << 30;
            Require(volume.Low, "Absolute low space");
        }

        static void LocalCounters()
        {
            using (var reader = new WindowsMemory())
            {
                MemorySample initial = reader.Read(0);
                Require(initial != null && initial.PhysicalTotal > 0 && initial.Available <= initial.PhysicalTotal
                    && initial.CommitLimit > 0, "Read live memory/commit using Windows API");
                Thread.Sleep(1100);
                MemorySample now = reader.Read(1.1);
                var traffic = WindowsNetwork.Read();
                VolumeSample drive = VolumeSample.SystemDrive();
                Require(traffic != null, "Read live network adapter table");
                Require(drive != null && drive.Free >= 0 && drive.Free <= drive.Total, "Read system drive");
                Console.WriteLine("Windows live: available {0:F2} GiB; commit {1:F2}/{2:F2} GiB; reads/s {3}; pagefile {4}; adapter count {5}; system disk {6:F1}% free",
                    now.Available / MemorySample.GiB, now.Commit / MemorySample.GiB, now.CommitLimit / MemorySample.GiB,
                    now.PageReads, now.PageFilePercent, traffic.Count, drive.FreePercent);
                foreach (var pair in traffic)
                    Console.WriteLine("Adapter {0:x}: RX {1}, TX {2}, up {3}", pair.Key, pair.Value.Received, pair.Value.Sent, pair.Value.Up);
            }
        }

        [STAThread]
        static int Main(string[] args)
        {
            TemperatureAndLegacyCache();
            NetworkGapsAndResets();
            PressureAndRecovery();
            LocalCounters();
            Console.WriteLine("PASS: Windows thermal/cache, network and pressure regressions.");
            return 0;
        }
    }
}
