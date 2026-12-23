using System;
using System.ComponentModel.Composition;
using System.Net.Http;
using System.Threading.Tasks;
using Blish_HUD;
using Blish_HUD.Controls;
using Blish_HUD.Modules;
using Blish_HUD.Settings;
using Gw2Rpc.BlishHud.Data;
using Gw2Rpc.BlishHud.Game;
using Gw2Rpc.BlishHud.Localization;
using Microsoft.Xna.Framework;

namespace Gw2Rpc.BlishHud;

/// <summary>Connects the presence to Blish HUD's life cycle.</summary>
[Export(typeof(Module))]
public sealed class Gw2RpcModule : Module {

    private static readonly Logger   Logger         = Logger.GetLogger<Gw2RpcModule>();
    private static readonly TimeSpan UpdateInterval = TimeSpan.FromSeconds(1);

    private readonly HttpClient _http = new() { Timeout = TimeSpan.FromSeconds(15) };

    private ModuleSettings   _settings = null!;
    private PresenceUpdater? _updater;
    private Task             _update        = Task.CompletedTask;
    private Task             _liveMapUpdate = Task.CompletedTask;
    private TimeSpan         _sinceLastUpdate;

    [ImportingConstructor]
    public Gw2RpcModule([Import("ModuleParameters")] ModuleParameters parameters) : base(parameters) { }

    protected override void DefineSettings(SettingCollection settings) => _settings = new ModuleSettings(settings);

    protected override void Initialize() {
        _settings.StoppedSharing += OnStoppedSharing;
        _settings.EnableHotkey();
    }

    protected override async Task LoadAsync() {
        _http.DefaultRequestHeaders.UserAgent.ParseAdd($"GW2RPC-BlishHUD/{GetType().Assembly.GetName().Version.ToString(3)}");

        var registry = await RegistryLoader.LoadAsync(_http).ConfigureAwait(false);
        _updater = new PresenceUpdater(registry, ModuleParameters.Gw2ApiManager, _http);
    }

    protected override void Update(GameTime gameTime) {
        _sinceLastUpdate += gameTime.ElapsedGameTime;

        if (_updater is not { } updater || _sinceLastUpdate < UpdateInterval) return;

        _sinceLastUpdate = TimeSpan.Zero;

        var request = GameService.GameIntegration.Gw2Instance.Gw2IsRunning ? CaptureRequest() : null;

        // Separate, so that a slow answer from elsewhere can never delay leaving the live map.
        StartNext(ref _liveMapUpdate, () => updater.UpdateLiveMapAsync(request));
        StartNext(ref _update,        () => updater.UpdateAsync(request));
    }

    /// <summary>Skips the update if the one before is still running.</summary>
    private static void StartNext(ref Task task, Func<Task> next) {
        if (!task.IsCompleted) return;
        if (task.Exception is { } error) Logger.Warn(error, "Could not finish an update.");

        task = Task.Run(next);
    }

    private UpdateRequest CaptureRequest() => new(CaptureGame(),
                                                  _settings.Presence,
                                                  _settings.Announcer,
                                                  Localizer.For(_settings.Language, GameService.Overlay.UserLocale.Value),
                                                  _settings.SharesPosition,
                                                  _settings.SharesName);

    private static GameSnapshot? CaptureGame() {
        var mumble    = GameService.Gw2Mumble;
        var character = mumble.PlayerCharacter;

        if (!GameService.GameIntegration.Gw2Instance.IsInGame || string.IsNullOrEmpty(character.Name)) return null;

        // Mumble Link's vertical axis is Y. The raw position is used because
        // PlayerCharacter.Position may be smoothed.
        var position = mumble.RawClient.AvatarPosition;

        return new GameSnapshot(character.Name,
                                mumble.CurrentMap.Id,
                                (int)character.Race,
                                (int)character.Profession,
                                character.Specialization,
                                (int)character.CurrentMount,
                                character.IsCommander,
                                character.IsInCombat,
                                new Position(position.X, position.Z, position.Y));
    }

    private static void OnStoppedSharing(object sender, EventArgs e) =>
        ScreenNotification.ShowNotification("You are no longer on the live map");

    protected override void Unload() {
        _settings.DisableHotkey();
        _settings.StoppedSharing -= OnStoppedSharing;

        _updater?.Dispose();
        _updater = null;
        _http.Dispose();
    }

}
