using System;
using System.Collections;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net.NetworkInformation;
using System.Runtime.InteropServices;
using System.Web.Script.Serialization;

namespace ResourceMonitoring
{
    sealed class TemperatureSample
    {
        public sealed class Sensor
        {
            public string Kind, Name;
            public double Value;

            public string Label
            {
                get
                {
                    int start = Name.LastIndexOf(" \u00B7 ", StringComparison.Ordinal);
                    return Name.Substring(start < 0 ? 0 : start + 3).TrimEnd(' ', '\u2691');
                }
            }
        }

        public readonly List<Sensor> Temperatures = new List<Sensor>();
        public readonly List<Sensor> Auxiliary = new List<Sensor>();
        public long Epoch;
        public string Updated;
        public Sensor Cpu;
        public double? Average, Min, Max;

        public static bool IsTemperature(string name, double value)
        {
            if (double.IsNaN(value) || value <= -40 || value >= 130) return false;
            string label = (name ?? "").ToLowerInvariant();
            return !label.Contains("tjmax") && !label.Contains("tj max") && !label.Contains("distance to")
                && !label.Contains("headroom") && !label.Contains("offset") && !label.Contains("threshold")
                && !label.Contains("warning") && !label.Contains("critical")
                && !label.Contains("limit") && !label.Contains("margin");
        }

        static int CpuPriority(Sensor sensor)
        {
            if (!string.Equals(sensor.Kind, "cpu", StringComparison.OrdinalIgnoreCase) || sensor.Value <= 0) return 0;
            string name = sensor.Label.ToLowerInvariant();
            if (name.Contains("socket") || name.Contains("proximity") || name.Contains("vrm")
                || name.Contains("ambient") || name.Contains("average")) return 0;
            if (name.Contains("ccd")) return 1;
            if (name.Contains("package") || name.Contains("tdie") || name.Contains("cpu die")) return 2;
            if (name.Contains("core") || name.Contains("cpu") || name.Contains("tctl")) return 1;
            return 0;
        }

        public static TemperatureSample FromJson(string json)
        {
            var data = new JavaScriptSerializer().Deserialize<Dictionary<string, object>>(json);
            if (data == null) return null;
            var sample = new TemperatureSample();
            long epoch;
            if (!long.TryParse(Text(data, "epoch"), NumberStyles.Integer, CultureInfo.InvariantCulture, out epoch))
                return null;
            sample.Epoch = epoch;
            sample.Updated = Text(data, "pembaruan");

            object readings;
            if (!data.TryGetValue("sensor", out readings) || !(readings is IList)) return null;
            foreach (object entry in (IList)readings)
            {
                var row = entry as Dictionary<string, object>;
                if (row == null) continue;
                double value;
                if (!double.TryParse(Text(row, "c"), NumberStyles.Float, CultureInfo.InvariantCulture, out value)
                    || double.IsNaN(value) || double.IsInfinity(value)) continue;
                string kind = Text(row, "kind"), name = Text(row, "name");
                var sensor = new Sensor { Kind = kind, Name = name == "" ? kind : name, Value = value };
                if (kind == "kipas" || kind == "daya")
                {
                    if (value >= 0 && value <= (kind == "kipas" ? 50000 : 1000)) sample.Auxiliary.Add(sensor);
                }
                else if (IsTemperature(sensor.Label, value)) sample.Temperatures.Add(sensor);
            }

            sample.Cpu = sample.Temperatures.Where(s => CpuPriority(s) != 0)
                .OrderByDescending(CpuPriority).ThenByDescending(s => s.Value).FirstOrDefault();
            if (sample.Temperatures.Count > 0)
            {
                sample.Min = sample.Temperatures.Min(s => s.Value);
                sample.Max = sample.Temperatures.Max(s => s.Value);
                sample.Average = sample.Temperatures.Average(s => s.Value);
            }
            return sample;
        }

        static string Text(Dictionary<string, object> row, string key)
        {
            object value;
            return row.TryGetValue(key, out value) ? Convert.ToString(value, CultureInfo.InvariantCulture) ?? "" : "";
        }

        public static TemperatureSample Read(string path, DateTime utcNow)
        {
            try
            {
                if (File.GetLastWriteTimeUtc(path) < utcNow.AddSeconds(-45)) return null;
                using (var file = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
                using (var reader = new StreamReader(file))
                {
                    if (file.Length > 1024 * 1024) return null;
                    TemperatureSample sample = FromJson(reader.ReadToEnd());
                    return sample != null && sample.Epoch >= utcNow.AddSeconds(-45).Ticks
                        && sample.Epoch <= utcNow.AddSeconds(10).Ticks ? sample : null;
                }
            }
            catch (IOException) { return null; }
            catch (UnauthorizedAccessException) { return null; }
            catch (ArgumentException) { return null; }
            catch (InvalidOperationException) { return null; }
        }
    }

    // Fire once per episode, leaving a band between entry and recovery thresholds.
    sealed class SustainedAlert
    {
        readonly double triggerDelay, recoveryDelay, maxGap;
        double? since, last;
        public bool Active { get; private set; }

        public SustainedAlert(double triggerDelay, double recoveryDelay, double maxGap)
        {
            this.triggerDelay = triggerDelay;
            this.recoveryDelay = recoveryDelay;
            this.maxGap = maxGap;
        }

        public bool Update(double now, bool? high, bool? recovered)
        {
            if (last.HasValue && now - last.Value > maxGap) since = null;
            last = now;
            bool condition = (Active ? recovered : high) == true;
            if (!condition) { since = null; return false; }
            if (!since.HasValue) since = now;
            if (now - since.Value < (Active ? recoveryDelay : triggerDelay)) return false;
            since = null;
            Active = !Active;
            return Active;
        }
    }

    sealed class MemorySample
    {
        public const double GiB = 1073741824.0;
        public ulong PhysicalTotal, Available, Commit, CommitLimit;
        public double? PageReads, PageFilePercent;
        public double Percent { get { return PhysicalTotal > 0 ? 100.0 * (PhysicalTotal - Available) / PhysicalTotal : 0; } }

        public bool UnderPressure
        {
            get
            {
                return CommitLimit > 0 && Commit >= CommitLimit * 0.95
                    || Available <= Math.Max(GiB, PhysicalTotal * 0.08) && PageReads >= 20;
            }
        }

        public bool Recovered
        {
            get
            {
                return CommitLimit > 0 && Commit < CommitLimit * 0.90
                    && (Available > Math.Max(1.5 * GiB, PhysicalTotal * 0.10) || PageReads < 10);
            }
        }
    }

    sealed class WindowsMemory : IDisposable
    {
        [StructLayout(LayoutKind.Sequential)]
        struct PerformanceInfo
        {
            public uint Size;
            public UIntPtr CommitTotal, CommitLimit, CommitPeak, PhysicalTotal, PhysicalAvailable, SystemCache,
                KernelTotal, KernelPaged, KernelNonpaged, PageSize;
            public uint HandleCount, ProcessCount, ThreadCount;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct CounterValue
        {
            public uint Status;
            public double Value;
        }

        [DllImport("psapi.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        static extern bool GetPerformanceInfo(out PerformanceInfo info, uint size);

        [DllImport("pdh.dll", CharSet = CharSet.Unicode)]
        static extern uint PdhOpenQuery(string source, UIntPtr user, out IntPtr query);
        [DllImport("pdh.dll", CharSet = CharSet.Unicode)]
        static extern uint PdhAddEnglishCounter(IntPtr query, string path, UIntPtr user, out IntPtr counter);
        [DllImport("pdh.dll")]
        static extern uint PdhCollectQueryData(IntPtr query);
        [DllImport("pdh.dll")]
        static extern uint PdhGetFormattedCounterValue(IntPtr counter, uint format, IntPtr type, out CounterValue value);
        [DllImport("pdh.dll")]
        static extern uint PdhCloseQuery(IntPtr query);

        IntPtr query, reads, pageFile;
        double nextOpen;

        public MemorySample Read(double now)
        {
            PerformanceInfo info;
            if (!GetPerformanceInfo(out info, (uint)Marshal.SizeOf(typeof(PerformanceInfo)))) return null;
            ulong pageSize = info.PageSize.ToUInt64(), total = info.PhysicalTotal.ToUInt64() * pageSize;
            if (total == 0) return null;
            var sample = new MemorySample {
                PhysicalTotal = total,
                Available = Math.Min(total, info.PhysicalAvailable.ToUInt64() * pageSize),
                Commit = info.CommitTotal.ToUInt64() * pageSize,
                CommitLimit = info.CommitLimit.ToUInt64() * pageSize
            };
            if (query == IntPtr.Zero && now >= nextOpen)
            {
                nextOpen = now + 60;
                if (PdhOpenQuery(null, UIntPtr.Zero, out query) == 0)
                {
                    if (PdhAddEnglishCounter(query, @"\Memory\Page Reads/sec", UIntPtr.Zero, out reads) != 0)
                        reads = IntPtr.Zero;
                    if (PdhAddEnglishCounter(query, @"\Paging File(_Total)\% Usage", UIntPtr.Zero, out pageFile) != 0)
                        pageFile = IntPtr.Zero;
                    if (reads == IntPtr.Zero && pageFile == IntPtr.Zero) Dispose();
                }
                else query = IntPtr.Zero;
            }
            if (query != IntPtr.Zero && PdhCollectQueryData(query) == 0)
            {
                sample.PageReads = ReadCounter(reads);
                sample.PageFilePercent = ReadCounter(pageFile);
            }
            return sample;
        }

        static double? ReadCounter(IntPtr counter)
        {
            const uint formatDouble = 0x200;
            CounterValue result;
            if (counter != IntPtr.Zero && PdhGetFormattedCounterValue(counter, formatDouble, IntPtr.Zero, out result) == 0
                && (result.Status == 0 || result.Status == 1) && result.Value >= 0 && !double.IsInfinity(result.Value))
                return result.Value;
            return null;
        }

        public void Dispose()
        {
            if (query != IntPtr.Zero) PdhCloseQuery(query);
            query = reads = pageFile = IntPtr.Zero;
        }
    }

    sealed class VolumeSample
    {
        public string Root;
        public long Total, Free;
        public double FreePercent { get { return 100.0 * Free / Total; } }
        public bool Low { get { return Free <= 15 * MemorySample.GiB || FreePercent <= 10 && Free <= 50 * MemorySample.GiB; } }
        public bool Recovered { get { return Free > 20 * MemorySample.GiB && (FreePercent > 12 || Free > 55 * MemorySample.GiB); } }

        public static VolumeSample SystemDrive()
        {
            try
            {
                var drive = new DriveInfo(Path.GetPathRoot(Environment.SystemDirectory));
                long total = drive.TotalSize;
                if (total > 0) return new VolumeSample { Root = drive.Name.TrimEnd('\\'), Total = total, Free = drive.AvailableFreeSpace };
            }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
            return null;
        }
    }

    sealed class NetworkCounter
    {
        public ulong Received, Sent;
        public bool Up;
    }

    sealed class ProcessSampler
    {
        sealed class Reading
        {
            public string Name;
            public long StartedAt;
            public double CpuMs;
        }

        public sealed class Result
        {
            public readonly Dictionary<string, double> Cpu = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
            public readonly Dictionary<string, double> Memory = new Dictionary<string, double>(StringComparer.OrdinalIgnoreCase);
            public double? OneDriveCpu;
        }

        readonly int session;
        Dictionary<int, Reading> previous = new Dictionary<int, Reading>();
        double last;

        public ProcessSampler()
        {
            using (Process current = Process.GetCurrentProcess()) session = current.SessionId;
        }

        static void Add(Dictionary<string, double> counts, string key, double value)
        {
            double prior;
            counts.TryGetValue(key, out prior);
            counts[key] = prior + value;
        }

        public Result Sample(double now)
        {
            var result = new Result();
            var current = new Dictionary<int, Reading>();
            double seconds = now - last;
            bool timed = last > 0 && seconds >= 0.5 && seconds <= 9;
            double processors = Math.Max(Environment.ProcessorCount, 1);
            foreach (Process proc in Process.GetProcesses())
            using (proc)
            {
                if (proc.Id == 0 || proc.Id == 4) continue;
                string name;
                try { name = proc.ProcessName; }
                catch (InvalidOperationException) { continue; }
                catch (System.ComponentModel.Win32Exception) { continue; }
                try { Add(result.Memory, name, proc.PrivateMemorySize64 / 1048576.0); }
                catch (InvalidOperationException) { }
                catch (System.ComponentModel.Win32Exception) { }
                try
                {
                    var reading = new Reading { Name = name, StartedAt = proc.StartTime.ToUniversalTime().Ticks,
                        CpuMs = proc.TotalProcessorTime.TotalMilliseconds };
                    current[proc.Id] = reading;
                    Reading prior;
                    if (!timed || !previous.TryGetValue(proc.Id, out prior) || prior.StartedAt != reading.StartedAt
                        || prior.Name != reading.Name || prior.CpuMs > reading.CpuMs) continue;
                    double pct = (reading.CpuMs - prior.CpuMs) / (seconds * 10.0 * processors);
                    Add(result.Cpu, name, pct);
                    if ((name.Equals("OneDrive", StringComparison.OrdinalIgnoreCase)
                        || name.Equals("OneDrive.Sync.Service", StringComparison.OrdinalIgnoreCase)) && proc.SessionId == session)
                        result.OneDriveCpu = result.OneDriveCpu.GetValueOrDefault() + pct;
                }
                catch (InvalidOperationException) { }
                catch (System.ComponentModel.Win32Exception) { }
            }
            previous = current;
            last = now;
            return result;
        }
    }

    sealed class NetworkTotals
    {
        public double Download, Upload, PeakDownload, PeakUpload, SessionDownload, SessionUpload, TotalDownload, TotalUpload;
        public bool HasRate, HasCounters;
        Dictionary<ulong, NetworkCounter> previous;
        double last;

        public void Update(Dictionary<ulong, NetworkCounter> current, double now)
        {
            double seconds = now - last;
            double received = 0, sent = 0;
            bool matched = false, changed = false;
            TotalDownload = TotalUpload = 0;
            HasCounters = current != null && current.Count != 0;
            if (HasCounters)
            {
                changed = previous == null || previous.Count != current.Count;
                foreach (var entry in current)
                {
                    NetworkCounter counter = entry.Value, prior;
                    TotalDownload += counter.Received;
                    TotalUpload += counter.Sent;
                    if (previous == null || !previous.TryGetValue(entry.Key, out prior) || prior.Up != counter.Up
                        || counter.Received < prior.Received || counter.Sent < prior.Sent)
                    {
                        changed = true;
                        continue;
                    }
                    if (!counter.Up) continue;
                    received += counter.Received - prior.Received;
                    sent += counter.Sent - prior.Sent;
                    matched = true;
                }
            }
            previous = current;
            last = now;

            bool smooth = HasRate && !changed && seconds < 3;
            HasRate = matched && seconds >= 0.2 && seconds <= 8;
            if (!HasRate) return;
            SessionDownload += received;
            SessionUpload += sent;
            Download = smooth ? 0.35 * received / seconds + 0.65 * Download : received / seconds;
            Upload = smooth ? 0.35 * sent / seconds + 0.65 * Upload : sent / seconds;
            PeakDownload = Math.Max(PeakDownload, Download);
            PeakUpload = Math.Max(PeakUpload, Upload);
        }
    }

    static class WindowsNetwork
    {
        [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
        struct InterfaceRow
        {
            public ulong Luid;
            public uint Index;
            public Guid Guid;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 257)] public string Alias;
            [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 257)] public string Description;
            public uint PhysicalAddressLength;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 32)] public byte[] PhysicalAddress;
            [MarshalAs(UnmanagedType.ByValArray, SizeConst = 32)] public byte[] PermanentPhysicalAddress;
            public uint Mtu, Type, TunnelType, MediaType, PhysicalMediumType, AccessType, DirectionType;
            public byte Flags;
            public uint OperStatus, AdminStatus, MediaConnectState;
            public Guid NetworkGuid;
            public uint ConnectionType;
            public ulong TransmitLinkSpeed, ReceiveLinkSpeed, InOctets, InUcastPkts, InNUcastPkts, InDiscards,
                InErrors, InUnknownProtos, InUcastOctets, InMulticastOctets, InBroadcastOctets, OutOctets,
                OutUcastPkts, OutNUcastPkts, OutDiscards, OutErrors, OutUcastOctets, OutMulticastOctets,
                OutBroadcastOctets, OutQLen;
        }

        [StructLayout(LayoutKind.Sequential)]
        struct InterfaceTable { public uint Count; public InterfaceRow First; }

        [DllImport("iphlpapi.dll")]
        static extern uint GetIfTable2(out IntPtr table);
        [DllImport("iphlpapi.dll")]
        static extern void FreeMibTable(IntPtr table);

        static readonly int RowOffset = Marshal.OffsetOf(typeof(InterfaceTable), "First").ToInt32();
        static readonly int RowSize = Marshal.SizeOf(typeof(InterfaceRow));

        public static Dictionary<ulong, NetworkCounter> Read()
        {
            IntPtr table;
            if (GetIfTable2(out table) != 0 || table == IntPtr.Zero) return null;
            try
            {
                int count = Marshal.ReadInt32(table);
                var physical = new Dictionary<ulong, NetworkCounter>();
                var byGuid = new Dictionary<Guid, KeyValuePair<ulong, NetworkCounter>>();
                for (int i = 0; i < count; i++)
                {
                    var row = (InterfaceRow)Marshal.PtrToStructure(IntPtr.Add(table, RowOffset + i * RowSize), typeof(InterfaceRow));
                    // Filter interfaces, loopback and tunnels would double-count traffic.
                    if ((row.Flags & 2) != 0 || row.Type == 24 || row.Type == 131) continue;
                    var counter = new NetworkCounter { Received = row.InOctets, Sent = row.OutOctets, Up = row.OperStatus == 1 };
                    if ((row.Flags & 5) == 5) physical[row.Luid] = counter;
                    if (counter.Up) byGuid[row.Guid] = new KeyValuePair<ulong, NetworkCounter>(row.Luid, counter);
                }
                if (physical.Count > 0) return physical;
                // VMs may have no hardware connector: count only up, gateway-bearing adapters.
                foreach (NetworkInterface nic in NetworkInterface.GetAllNetworkInterfaces())
                {
                    Guid id;
                    KeyValuePair<ulong, NetworkCounter> row;
                    if (Guid.TryParse(nic.Id, out id) && byGuid.TryGetValue(id, out row)
                        && nic.GetIPProperties().GatewayAddresses.Count > 0) physical[row.Key] = row.Value;
                }
                return physical;
            }
            catch (NetworkInformationException) { return null; }
            finally { FreeMibTable(table); }
        }
    }
}
