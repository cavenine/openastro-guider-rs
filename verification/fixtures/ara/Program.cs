using System.Diagnostics;
using System.Net.Sockets;
using System.Text.Json;
using System.Threading.Channels;
using OpenAstroAra.Equipment.Equipment.MyGuider.PHD2.PhdEvents;
using System.Net;
using System.Reflection;
using OpenAstroAra.Equipment.Equipment.MyGuider.PHD2;
using OpenAstroAra.Profile.Interfaces;

bool simulator = args.Length == 2 && args[1] == "--simulator";
bool replay = args.Length == 2 && !simulator;
using var daemon = Process.Start(new ProcessStartInfo(args[0], replay ? "--replay --port 0" : simulator ? "--simulator --port 0" : "--port 0") {
    RedirectStandardInput = replay,
    RedirectStandardOutput = true,
    UseShellExecute = false
});
try {
    await Probe().WaitAsync(TimeSpan.FromSeconds(15));
} catch (Exception error) {
    Console.Error.WriteLine(error.Message);
    Environment.ExitCode = 1;
} finally {
    if (!daemon.HasExited) daemon.Kill();
    await daemon.WaitForExitAsync();
}

async Task Probe() {
    string startup = await daemon.StandardOutput.ReadLineAsync();
    const string prefix = "Listening on 127.0.0.1:";
    if (startup == null || !startup.StartsWith(prefix, StringComparison.Ordinal)
        || !ushort.TryParse(startup[prefix.Length..], out var port) || port == 0)
        throw new Exception($"Expected {prefix}<port>, got {startup ?? "EOF"}");

    Profile.Settings = new OpenAstroAra.Profile.GuiderSettings {
        PHD2ServerHost = "127.0.0.1", PHD2ServerPort = port, PHD2ProfileId = 1,
        RAAggressiveness = 0, DecAggressiveness = 0, MinimumMove = 0, DecMinimumMove = 0,
        GuideExposureMs = 2000, DecGuideMode = "north", GuideCameraGain = 37
    };
    using var client = new PHD2Guider(DispatchProxy.Create<IProfileService, Profile>());
    if (simulator) {
        await ConnectSimulator(client, port);
        return;
    }
    var events = new System.Collections.Concurrent.ConcurrentQueue<string>();
    var ready = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    client.PropertyChanged += (_, change) => {
        if (change.PropertyName is "Version" or "AppState") {
            events.Enqueue(change.PropertyName);
            if (events.Count == 2) ready.TrySetResult();
        }
    };

    // Enter Connect's event listener directly to skip profile writes and equipment setup.
    const BindingFlags flags = BindingFlags.Instance | BindingFlags.NonPublic;
    var type = typeof(PHD2Guider);
    Task Listen() {
        type.GetField("phd2Ip", flags).SetValue(client, IPAddress.Loopback);
        type.GetField("_tcs", flags).SetValue(client, new TaskCompletionSource<bool>());
        return (Task)type.GetMethod("RunListener", flags).Invoke(client, null);
    }
    var listener = Listen();
    await Task.WhenAny(ready.Task, listener);
    Check("event order", "Version,AppState", string.Join(",", events));
    Check("event socket", true, client.Connected);
    var version = client.Version;
    Check("Version", ("openastro-guider", "0.0.0", "rs", 1, true),
        (version.Fork, version.PHDVersion, version.PHDSubver, version.MsgVersion, version.OverlapSupport));
    Check("AppState", "Stopped", client.State);

    async Task<T> Query<T>(Phd2Method request) where T : PhdMethodResponse {
        var reply = await client.SendMessage<T>(request, 3000, notifyOnError: false);
        if (reply.error != null)
            throw new Exception($"{request.Method}: unexpected error {reply.error.code} {reply.error.message}");
        if (reply.id != request.Id || reply.jsonrpc != "2.0")
            throw new Exception($"{request.Method}: expected JSON-RPC 2.0 id {request.Id}, got {reply.jsonrpc} id {reply.id}");
        return reply;
    }

    if (replay) {
        var frames = File.ReadAllLines(args[1]);
        var steps = Channel.CreateUnbounded<PhdEventGuideStep>();
        client.GuideEvent += (_, step) => steps.Writer.TryWrite((PhdEventGuideStep)step);
        var guiding = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        client.PropertyChanged += (_, change) => {
            if (change.PropertyName == "AppState" && client.State == "Guiding")
                guiding.TrySetResult();
        };

        async Task Frame(int index) {
            await daemon.StandardInput.WriteLineAsync(frames[index]);
            var decision = await daemon.StandardOutput.ReadLineAsync();
            Check($"frame {index + 1} time (ms)", frames[index].Split(' ')[0], decision?.Split(' ')[0]);
        }

        async Task Step(int frame, double x, double y, string ra, double raMs, string dec, double decMs) {
            var step = await steps.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(3));
            Check("GuideStep", ((double)frame, "Replay", x, y), (step.Frame, step.Mount, step.Dx, step.Dy));
            Check("Ara residuals (px)", (-x, y, x, y),
                (step.RADistanceRaw, step.DECDistanceRaw, step.RADistanceGuide, step.DECDistanceGuide));
            Check("Ara pulse (ms)", (ra, raMs, dec, decMs),
                (step.RADirection, step.RADuration, step.DECDirection, step.DECDuration));
        }

        await Frame(0);
        await guiding.Task.WaitAsync(TimeSpan.FromSeconds(3));
        Check("active state", "Guiding", client.State);
        await Frame(1);
        await Step(2, 0.4, 0.6, "West", 100, "South", -120);
        client.Disconnect();
        await listener;
        Check("active disconnect", false, client.Connected);
        Check("cleared state", "", client.State);

        await Frame(2);
        guiding = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
        events.Clear();
        listener = Listen();
        await guiding.Task.WaitAsync(TimeSpan.FromSeconds(3));
        Check("reconnect first event", "Version", events.First());
        Check("reconnect snapshot", "Guiding", client.State);
        Check("active get_app_state", "Guiding", (await Query<GenericPhdMethodResponse>(new Phd2GetAppState())).result);
        await Frame(3);
        await Step(4, 2, -2, "West", 300, "North", 250);
        client.Disconnect();
        await listener;
        Check("final disconnect", false, client.Connected);
        daemon.StandardInput.Close();
        await daemon.WaitForExitAsync();
        Check("replay exit code", 0, daemon.ExitCode);
        return;
    }

    var reply = await Query<Phd2GetVersionResponse>(new Phd2GetVersion());
    var result = reply.result;
    Check("get_version", ("openastro-guider", "0.0.0-rs", "0.0.0", "rs", (int?)1, (bool?)true),
        (result?.Fork, result?.Version, result?.PhdVersion, result?.PhdSubver, result?.MsgVersion, result?.OverlapSupport));
    var state = await Query<GenericPhdMethodResponse>(new Phd2GetAppState());
    Check("get_app_state", "Stopped", state.result);
    var equipment = await Query<BooleanPhdMethodResponse>(new Phd2GetConnected());
    Check("get_connected", (bool?)false, equipment.result);
    Check("event socket after requests", true, client.Connected);
    client.Disconnect();
    await listener;
    Check("connected after disconnect", false, client.Connected);
    Check("daemon exited", false, daemon.HasExited);
}

static async Task ConnectSimulator(PHD2Guider client, int port) {
    // Use independent sockets so readbacks cannot come from Ara's settings or cache.
    async Task<JsonElement> Read(string method) {
        using var socket = new TcpClient();
        await socket.ConnectAsync(IPAddress.Loopback, port);
        using var stream = socket.GetStream();
        using var reader = new StreamReader(stream);
        using var writer = new StreamWriter(stream) { AutoFlush = true };
        await writer.WriteLineAsync(JsonSerializer.Serialize(new { method, id = 1 }));
        while (await reader.ReadLineAsync() is string line) {
            using var doc = JsonDocument.Parse(line);
            var message = doc.RootElement;
            if (message.TryGetProperty("Event", out _)) continue;
            if (message.GetProperty("id").GetInt32() != 1 || !message.TryGetProperty("result", out var result))
                throw new Exception($"{method}: expected successful reply, got {line}");
            return result.Clone();
        }
        throw new Exception($"{method}: unexpected EOF");
    }

    Check("initial equipment", false, (await Read("get_connected")).GetBoolean());
    Check("initial exposure (ms)", 1000, (await Read("get_exposure")).GetInt32());
    Check("initial Dec mode", "Auto", (await Read("get_dec_guide_mode")).GetString());
    Check("initial gain (%)", 0, (await Read("get_camera_gain")).GetProperty("Gain").GetInt32());
    Check("Connect", true, await client.Connect(CancellationToken.None));
    Check("Ara connected", true, client.Connected);
    Check("Ara fork", "openastro-guider", client.GuiderFork);
    Check("Ara version", "0.0.0-rs", client.GuiderVersion);
    Check("selected profile", ((int?)1, "Simulator"), (client.SelectedProfile?.Id, client.SelectedProfile?.Name));
    Check("listed profiles", "1 Simulator", string.Join(",", client.ProfilesSnapshot.Select(p => $"{p.Id} {p.Name}")));
    Check("rejected engine settings", 0, client.LastPushNotApplied.Count);
    Check("Ara pixel scale", 1.5, client.PixelScale);
    Check("Ara shift enabled", false, client.ShiftEnabled);
    Check("equipment", true, (await Read("get_connected")).GetBoolean());
    Check("exposure (ms)", 2000, (await Read("get_exposure")).GetInt32());
    Check("Dec mode", "North", (await Read("get_dec_guide_mode")).GetString());
    var gain = await Read("get_camera_gain");
    Check("gain (%)", (true, 37), (gain.GetProperty("HasGainControl").GetBoolean(), gain.GetProperty("Gain").GetInt32()));
    Check("lock shift", false, (await Read("get_lock_shift_params")).GetProperty("enabled").GetBoolean());
    var disconnected = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    client.PHD2ConnectionLost += (_, _) => disconnected.TrySetResult();
    client.Disconnect();
    await disconnected.Task;
    Check("Ara connected after disconnect", false, client.Connected);
    Check("equipment after Ara disconnect", true, (await Read("get_connected")).GetBoolean());
}

static void Check<T>(string label, T expected, T actual) {
    if (!Equals(expected, actual))
        throw new Exception($"{label}: expected {expected}, got {actual}");
    Console.WriteLine($"{label}: {actual}");
}

public class Profile : DispatchProxy {
    public static IGuiderSettings Settings;
    protected override object Invoke(MethodInfo method, object[] args) => method.Name switch {
        "get_ActiveProfile" => Create<IProfile, Profile>(),
        "get_GuiderSettings" => Settings,
        "get_Id" => Guid.Empty,
        "get_Name" => "Test",
        _ => throw new NotSupportedException(method.Name)
    };
}
