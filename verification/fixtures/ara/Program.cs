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
bool bridge = args.Length == 2 && args[1] == "--bridge-simulator";
bool replay = args.Length == 2 && !simulator && !bridge;
string mode = replay ? "--replay " : simulator || bridge ? args[1] + " " : "";
using var daemon = Process.Start(new ProcessStartInfo(args[0], mode + "--port 0") {
    RedirectStandardInput = replay,
    RedirectStandardOutput = true,
    UseShellExecute = false
});
try {
    await Probe().WaitAsync(TimeSpan.FromSeconds(bridge ? 40 : 15));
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
        GuideExposureMs = bridge ? 1000 : 2000, DecGuideMode = bridge ? "auto" : "north",
        GuideCameraGain = bridge ? 0 : 37, PHD2ROIPct = 100, AutoRetryStartGuiding = false,
        DitherMainPx = 1, DitherRAOnly = true, SettleArcsec = 2.25, SettleTime = 1, SettleTimeout = 10
    };
    using var client = new PHD2Guider(DispatchProxy.Create<IProfileService, Profile>());
    if (simulator || bridge) {
        await ConnectSimulator(client, port, bridge);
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
            var line = await daemon.StandardOutput.ReadLineAsync()
                ?? throw new Exception($"frame {index + 1}: unexpected EOF");
            using var decision = JsonDocument.Parse(line);
            Check($"frame {index + 1} time (ms)", ulong.Parse(frames[index].Split(' ')[0]),
                decision.RootElement.GetProperty("elapsed_ms").GetUInt64());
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

static async Task ConnectSimulator(PHD2Guider client, int port, bool bridge) {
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
    if (!bridge) Check("initial gain (%)", 0, (await Read("get_camera_gain")).GetProperty("Gain").GetInt32());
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
    Check("exposure (ms)", bridge ? 1000 : 2000, (await Read("get_exposure")).GetInt32());
    Check("Dec mode", bridge ? "Auto" : "North", (await Read("get_dec_guide_mode")).GetString());
    Check("lock shift", false, (await Read("get_lock_shift_params")).GetProperty("enabled").GetBoolean());
    var gain = await Read("get_camera_gain");
    if (bridge) {
        Check("gain control", false, gain.GetProperty("HasGainControl").GetBoolean());
        await GuideWithBridge(client);
        Check("equipment after release", false, (await Read("get_connected")).GetBoolean());
    } else {
        Check("gain (%)", (true, 37), (gain.GetProperty("HasGainControl").GetBoolean(), gain.GetProperty("Gain").GetInt32()));
    }
    var disconnected = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    client.PHD2ConnectionLost += (_, _) => disconnected.TrySetResult();
    client.Disconnect();
    await disconnected.Task;
    Check("Ara connected after disconnect", false, client.Connected);
    Check("equipment after Ara disconnect", !bridge, (await Read("get_connected")).GetBoolean());
}

static async Task GuideWithBridge(PHD2Guider client) {
    var markers = Channel.CreateBounded<PhdGuiderMarkerEventArgs>(32);
    var correction = new TaskCompletionSource<PhdEventGuideStep>(TaskCreationOptions.RunContinuationsAsynchronously);
    var stopped = new TaskCompletionSource(TaskCreationOptions.RunContinuationsAsynchronously);
    client.MarkerEvent += (_, marker) => {
        if (!markers.Writer.TryWrite(marker))
            markers.Writer.TryComplete(new Exception("Ara marker queue full"));
    };
    client.PropertyChanged += (_, change) => {
        if (change.PropertyName == "AppState" && client.State == "Stopped") stopped.TrySetResult();
    };

    async Task<PhdGuiderMarkerEventArgs> Marker(string kind) {
        var marker = await markers.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(3));
        Check("Ara marker", kind, marker.Kind);
        return marker;
    }

    async Task Settled() {
        await Marker("settle_begin");
        var done = await Marker("settling");
        do {
            Check("settle hold (s)", (double?)1, done.SettleTimeSec);
            done = await markers.Reader.ReadAsync().AsTask().WaitAsync(TimeSpan.FromSeconds(3));
        } while (done.Kind == "settling");
        Check("Ara marker", "settle_done", done.Kind);
        Check("settle status", (int?)0, done.Status);
        Check("settle error", null, done.Error);
        Check("Ara settle error", null, client.LastSettleError);
        Check("Ara settling", false, client.Settling);
        Check("Ara state", "Guiding", client.State);
    }

    Check("StartGuiding", true, await client.StartGuiding(false, null, CancellationToken.None));
    await Marker("guiding_started");
    await Settled();
    Check("dither and settle (guide px)", (1.0, 2.25, 1.5), client.DitherInGuidePixels());
    client.GuideEvent += (_, step) => {
        if (step is PhdEventGuideStep guide && guide.RADuration != 0) correction.TrySetResult(guide);
    };
    Check("Dither", true, await client.Dither(null, CancellationToken.None));
    var offset = await Marker("dithered");
    Check("dither offset (px)", ((double?)-1, (double?)0), (offset.Dx, offset.Dy));
    await Settled();
    var pulse = await correction.Task.WaitAsync(TimeSpan.FromSeconds(3));
    Check("Ara correction (ms)", ("West", 250.0, 0.0), (pulse.RADirection, pulse.RADuration, pulse.DECDuration));
    Check("StopGuiding", true, await client.StopGuiding(CancellationToken.None));
    await Marker("guiding_stopped");
    await stopped.Task.WaitAsync(TimeSpan.FromSeconds(3));
    Check("Ara state", "Stopped", client.State);
    var ledger = Environment.GetEnvironmentVariable("BRIDGE_LEDGER")
        ?? throw new Exception("Launch through verification/fixtures/bridge/alpha.py");
    int count = 0;
    foreach (var line in File.ReadLines(ledger)) {
        using var row = JsonDocument.Parse(line);
        var entry = row.RootElement;
        Check($"Bridge pulse {++count} (direction, ms)", (3, 250),
            (entry.GetProperty("direction").GetInt32(), entry.GetProperty("duration_ms").GetInt32()));
    }
    Check("Bridge received a pulse", true, count > 0);
    var release = new Phd2SetConnected { Parameters = new[] { false } };
    var reply = await client.SendMessage<GenericPhdMethodResponse>(release, 3000, notifyOnError: false);
    Check("set_connected false", null, reply.error);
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
        "get_CameraSettings" => Create<ICameraSettings, Profile>(),
        "get_TelescopeSettings" => Create<ITelescopeSettings, Profile>(),
        "get_PixelSize" or "get_FocalLength" => 0.0,
        "get_Id" => Guid.Empty,
        "get_Name" => "Test",
        _ => throw new NotSupportedException(method.Name)
    };
}
