using System;
using System.IO;
using System.Threading;
using System.Collections.Concurrent;
using System.Runtime.InteropServices;
using System.Runtime.Serialization;
using System.Runtime.Serialization.Json;
using NAudio.Wave;
using NAudio.Wave.Asio;

// The audio callback only converts and queues bounded PCM blocks. Disk I/O and
// protocol output stay on the host thread. An overrun fails explicitly.
public static class PureDubInput
{
    const int Rate = 48000;
    [DataContract]
    public class Packet {
        [DataMember(EmitDefaultValue=false)] public string kind;
        [DataMember(EmitDefaultValue=false)] public string[] drivers;
        [DataMember(EmitDefaultValue=false)] public string[] channels;
        [DataMember(EmitDefaultValue=false)] public string driver;
        [DataMember(EmitDefaultValue=false)] public string mode;
        [DataMember(EmitDefaultValue=false)] public string path;
        [DataMember(EmitDefaultValue=false)] public int[] current;
        [DataMember(EmitDefaultValue=false)] public int[] peaks;
        [DataMember(EmitDefaultValue=false)] public long[] clipped;
        [DataMember(EmitDefaultValue=false)] public long frames;
        [DataMember(EmitDefaultValue=false)] public double seconds;
        [DataMember(EmitDefaultValue=false)] public double writingSeconds;
    }
    static void Send(Packet value) {
        using (var stream = new MemoryStream()) {
            new DataContractJsonSerializer(typeof(Packet)).WriteObject(stream, value);
            Console.WriteLine(System.Text.Encoding.UTF8.GetString(stream.ToArray()));
        }
    }
    static Packet Read(string value) {
        using (var stream = new MemoryStream(System.Text.Encoding.UTF8.GetBytes(value))) {
            return (Packet)new DataContractJsonSerializer(typeof(Packet)).ReadObject(stream);
        }
    }
    public static int Read24(IntPtr data, int frame, AsioSampleType type)
    {
        if (type == AsioSampleType.Int32LSB) return Marshal.ReadInt32(data, frame * 4) >> 8;
        if (type == AsioSampleType.Int16LSB) return Marshal.ReadInt16(data, frame * 2) << 8;
        if (type == AsioSampleType.Int24LSB) {
            int at = frame * 3;
            return Marshal.ReadByte(data, at) | (Marshal.ReadByte(data, at + 1) << 8)
                | ((sbyte)Marshal.ReadByte(data, at + 2) << 16);
        }
        throw new NotSupportedException("This input format is not supported: " + type);
    }
    public static void Run()
    {
        var names = AsioOut.GetDriverNames();
        Send(new Packet { kind = "drivers", drivers = names });
        string initial = Console.ReadLine();
        if (initial == null) return;
        var request = Read(initial);
        if (request.kind != "connect") return;
        string driver = request.driver;
        if (Array.IndexOf(names, driver) < 0) throw new Exception("Choose an installed ASIO input driver.");
        using (var input = new AsioOut(driver)) {
        input.InputChannelOffset = 0;
        input.InitRecordAndPlayback(null, 2, Rate);
        var commands = new ConcurrentQueue<string>();
        var reader = new Thread(() => {
            string line;
            while ((line = Console.ReadLine()) != null) commands.Enqueue(line);
            commands.Enqueue("{\"kind\":\"quit\"}");
        });
        reader.IsBackground = true;
        reader.Start();
        var blocks = new ConcurrentQueue<byte[]>();
        Exception failure = null;
        bool accepting = true;
        long received = 0;
        input.AudioAvailable += (_, e) => {
            if (!Volatile.Read(ref accepting)) return;
            try {
                if (blocks.Count >= 512) throw new Exception("Audio buffer overrun. Recording stopped; partial WAV retained. Close other apps and retry.");
                byte[] bytes = new byte[e.SamplesPerBuffer * 6];
                for (int frame = 0; frame < e.SamplesPerBuffer; frame++) {
                    for (int channel = 0; channel < 2; channel++) {
                        int value = Read24(e.InputBuffers[channel], frame, e.AsioSampleType);
                        int at = frame * 6 + channel * 3;
                        bytes[at] = (byte)value; bytes[at + 1] = (byte)(value >> 8); bytes[at + 2] = (byte)(value >> 16);
                    }
                }
                blocks.Enqueue(bytes);
                Interlocked.Add(ref received, e.SamplesPerBuffer);
            } catch (Exception error) { Interlocked.CompareExchange(ref failure, error, null); }
        };
        input.PlaybackStopped += (_, e) => {
            if (e.Exception != null) Interlocked.CompareExchange(ref failure, e.Exception, null);
        };
        WaveFileWriter writer = null;
        string path = "", mode = "";
        long written = 0, limit = 0, measured = 0;
        int[] held = new int[2], recent = new int[2];
        long[] clipped = new long[2];
        var clock = System.Diagnostics.Stopwatch.StartNew();
        long lastStatus = 0, lastAudio = 0, lastReceived = 0;
        bool quit = false;
        Action finish = () => {
            if (writer == null) return;
            writer.Dispose(); writer = null;
            Send(new Packet { kind = "saved", mode = mode, path = path, frames = written, seconds = written / (double)Rate });
            mode = "";
        };
        try {
            input.Play();
            Send(new Packet { kind = "connected", driver = driver, channels = new [] { input.AsioInputChannelName(0), input.AsioInputChannelName(1) } });
            while (!quit) {
                if (failure != null) throw failure;
                // Bound each pass so commands and UI updates cannot starve.
                byte[] bytes;
                for (int batch = 0; batch < 512 && blocks.TryDequeue(out bytes); batch++) {
                    for (int at = 0; at < bytes.Length; at += 6) {
                        for (int ch = 0; ch < 2; ch++) {
                            int index = at + ch * 3;
                            int value = bytes[index] | (bytes[index + 1] << 8) | ((sbyte)bytes[index + 2] << 16);
                            int magnitude = Math.Abs(value);
                            held[ch] = Math.Max(held[ch], magnitude); recent[ch] = Math.Max(recent[ch], magnitude);
                            if (magnitude >= 8388607) clipped[ch]++;
                        }
                    }
                    measured += bytes.Length / 6;
                    if (writer != null) {
                        int frames = (int)Math.Min(bytes.Length / 6, limit - written);
                        writer.Write(bytes, 0, frames * 6); written += frames;
                        if (written == limit) finish();
                    }
                }
                string command;
                while (commands.TryDequeue(out command)) {
                    var root = Read(command);
                    string kind = root.kind;
                    if (kind == "quit") { quit = true; break; }
                    if (kind == "reset") { held = new int[2]; clipped = new long[2]; measured = 0; }
                    if (kind == "stop") finish();
                    if (kind == "sample" || kind == "record") {
                        if (writer != null) throw new Exception("A recording is already in progress.");
                        path = root.path;
                        writer = new WaveFileWriter(new FileStream(path, FileMode.CreateNew, FileAccess.Write), new WaveFormat(Rate, 24, 2));
                        mode = kind; written = 0;
                        // Two hours stays below the standard RIFF WAV 4 GiB limit.
                        limit = (kind == "sample" ? 10L : 7200L) * Rate;
                        Send(new Packet { kind = "writing", mode = mode, path = path });
                    }
                }
                long now = clock.ElapsedMilliseconds;
                long currentReceived = Interlocked.Read(ref received);
                if (currentReceived != lastReceived) { lastAudio = now; lastReceived = currentReceived; }
                if (now - lastAudio > 3000) throw new Exception("Input stopped delivering audio. Check the USB connection and reconnect; any partial WAV is retained.");
                if (now - lastStatus >= 100) {
                    Send(new Packet { kind = "levels", current = recent, peaks = held, clipped = clipped,
                        seconds = measured / (double)Rate, writingSeconds = written / (double)Rate, mode = mode });
                    recent = new int[2]; lastStatus = now;
                }
                Thread.Sleep(5);
            }
        } finally {
            Volatile.Write(ref accepting, false);
            input.Stop();
            // Finalize the header even on disk/driver failure. Never report a
            // failed partial recording as a successful take.
            if (writer != null) { writer.Dispose(); writer = null; }
        }
        }
    }
}
