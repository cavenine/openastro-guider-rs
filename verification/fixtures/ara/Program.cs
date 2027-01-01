using System.Diagnostics;
using System.Net;
using System.Reflection;
using OpenAstroAra.Equipment.Equipment.MyGuider.PHD2;
using OpenAstroAra.Profile.Interfaces;

using var daemon = Process.Start(new ProcessStartInfo(args.Single(), "--port 0") {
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

    Profile.Port = port;
    using var client = new PHD2Guider(DispatchProxy.Create<IProfileService, Profile>());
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
    type.GetField("phd2Ip", flags).SetValue(client, IPAddress.Loopback);
    type.GetField("_tcs", flags).SetValue(client, new TaskCompletionSource<bool>());
    var listener = (Task)type.GetMethod("RunListener", flags).Invoke(client, null);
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

static void Check<T>(string label, T expected, T actual) {
    if (!Equals(expected, actual))
        throw new Exception($"{label}: expected {expected}, got {actual}");
    Console.WriteLine($"{label}: {actual}");
}

public class Profile : DispatchProxy {
    public static int Port;
    protected override object Invoke(MethodInfo method, object[] args) => method.Name switch {
        "get_ActiveProfile" => Create<IProfile, Profile>(),
        "get_GuiderSettings" => Create<IGuiderSettings, Profile>(),
        "get_PHD2ServerPort" => Port,
        _ => throw new NotSupportedException(method.Name)
    };
}
