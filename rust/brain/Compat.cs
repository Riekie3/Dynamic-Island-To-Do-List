// Stand-ins with the names of the few WPF types the linked files use. They hold no logic of their own:
// colours are plain values, timers share one Windows timer, windows and dialogs become messages to Rust.
#pragma warning disable CS0067 // events that exist only so the linked files compile

using System.ComponentModel;
using System.Runtime.InteropServices;
using System.Text.Json.Nodes;
using TaskIsland.Brain;

namespace System.Windows.Media
{
    public readonly record struct Color(byte A, byte R, byte G, byte B)
    {
        public static Color FromRgb(byte r, byte g, byte b) => new(255, r, g, b);
        public static Color FromArgb(byte a, byte r, byte g, byte b) => new(a, r, g, b);
    }

    public abstract class Brush { public void Freeze() { } }
    public sealed class SolidColorBrush(Color color) : Brush { public Color Color { get; } = color; }
    public static class Brushes { public static readonly Brush Transparent = new SolidColorBrush(default); }

    public static class ColorConverter
    {
        /// <summary>"#RRGGBB" only: the database holds nothing else.</summary>
        public static object ConvertFromString(string s)
        {
            if (s.Length != 7 || s[0] != '#') throw new FormatException($"Not a colour: {s}");
            return Color.FromRgb(Convert.ToByte(s[1..3], 16), Convert.ToByte(s[3..5], 16), Convert.ToByte(s[5..7], 16));
        }
    }
}

namespace System.Windows.Threading
{
    public enum DispatcherPriority { Background, Normal }

    /// <summary>Same behaviour as WPF's timer: repeats until stopped, and setting Interval while running restarts the wait.</summary>
    public sealed class DispatcherTimer(DispatcherPriority priority = DispatcherPriority.Background)
    {
        private static readonly List<DispatcherTimer> Running = [];
        private TimeSpan _interval;
        private long _due;

        public DispatcherPriority Priority { get; } = priority;
        public event EventHandler? Tick;
        public object? Tag { get; set; }
        public bool IsEnabled { get; private set; }
        public TimeSpan Interval
        {
            get => _interval;
            set { _interval = value; if (IsEnabled) Arm(); }
        }

        public void Start()
        {
            if (IsEnabled) return;
            IsEnabled = true;
            Running.Add(this);
            Arm();
        }

        public void Stop()
        {
            if (!IsEnabled) return;
            IsEnabled = false;
            Running.Remove(this);
            Host.ArmTimer();
        }

        private void Arm()
        {
            _due = Environment.TickCount64 + (long)Math.Ceiling(_interval.TotalMilliseconds);
            Host.ArmTimer();
        }

        internal static void RunDue()
        {
            foreach (var t in Running.ToArray())
            {
                if (!t.IsEnabled || t._due > Environment.TickCount64) continue;
                t._due = Environment.TickCount64 + (long)Math.Ceiling(t._interval.TotalMilliseconds);
                Exports.Guard(() => t.Tick?.Invoke(t, EventArgs.Empty));
            }
        }

        internal static int MillisecondsToNext() => Running.Count == 0
            ? -1
            : (int)Math.Clamp(Running.Min(t => t._due) - Environment.TickCount64, 0, int.MaxValue);
    }

    public sealed class Dispatcher
    {
        public void BeginInvoke(Action action) => Host.Post(action);
        public void BeginInvoke(Action action, DispatcherPriority _) => Host.Post(action);
    }
}

namespace System.Windows
{
    public class Application
    {
        public static Application Current { get; } = new TaskIsland.App.App();
        public Threading.Dispatcher Dispatcher { get; } = new();
    }

    /// <summary>Only a name: Rust knows which window owns a dialog.</summary>
    public class Window { }

    public static partial class SystemParameters
    {
        public static event PropertyChangedEventHandler? StaticPropertyChanged;
        public static bool IsRemoteSession => GetSystemMetrics(0x1000) != 0;
        public static bool ClientAreaAnimation => !SystemParametersInfoW(0x1042, 0, out int on, 0) || on != 0;

        internal static void SettingChanged() =>
            StaticPropertyChanged?.Invoke(null, new PropertyChangedEventArgs(nameof(ClientAreaAnimation)));

        [LibraryImport("user32.dll")] private static partial int GetSystemMetrics(int index);
        [LibraryImport("user32.dll")]
        [return: MarshalAs(UnmanagedType.Bool)]
        private static partial bool SystemParametersInfoW(uint action, uint param, out int value, uint flags);
    }
}

namespace System.Windows.Interop
{
    public delegate IntPtr HwndSourceHook(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled);

    public sealed class HwndSourceParameters(string name)
    {
        public string Name { get; } = name;
        public int WindowStyle { get; set; }
        public int ExtendedWindowStyle { get; set; }
        public int Width { get; set; }
        public int Height { get; set; }
    }

    /// <summary>Windows are made by Rust; it forwards their messages with ti_message, which ends up in these hooks.</summary>
    public sealed class HwndSource : IDisposable
    {
        private static readonly Dictionary<IntPtr, HwndSource> All = [];
        private readonly List<HwndSourceHook> _hooks = [];

        private HwndSource(IntPtr handle) { Handle = handle; All[handle] = this; }

        /// <summary>The hidden notice window. Rust creates it before ti_init and passes its handle in the options.</summary>
        public HwndSource(HwndSourceParameters _) : this(Exports.NoticeWindow) { }

        public IntPtr Handle { get; }
        public static HwndSource FromHwnd(IntPtr hwnd) => All.TryGetValue(hwnd, out var s) ? s : new HwndSource(hwnd);
        public void AddHook(HwndSourceHook hook) => _hooks.Add(hook);
        public void RemoveHook(HwndSourceHook hook) => _hooks.Remove(hook);
        public void Dispose() => All.Remove(Handle);

        internal static bool Dispatch(IntPtr hwnd, int msg, IntPtr w, IntPtr l)
        {
            bool handled = false;
            if (All.TryGetValue(hwnd, out var source))
                foreach (var hook in source._hooks.ToArray()) hook(hwnd, msg, w, l, ref handled);
            return handled;
        }
    }
}

namespace Microsoft.Win32
{
    public enum PowerModes { Resume = 1, StatusChange = 2, Suspend = 3 }
    public sealed class PowerModeChangedEventArgs(PowerModes mode) : EventArgs { public PowerModes Mode { get; } = mode; }
    public delegate void PowerModeChangedEventHandler(object sender, PowerModeChangedEventArgs e);

    /// <summary>The numbers are those of WM_WTSSESSION_CHANGE.</summary>
    public enum SessionSwitchReason
    {
        ConsoleConnect = 1, ConsoleDisconnect, RemoteConnect, RemoteDisconnect, SessionLogon, SessionLogoff, SessionLock,
        SessionUnlock, SessionRemoteControl,
    }
    public sealed class SessionSwitchEventArgs(SessionSwitchReason reason) : EventArgs { public SessionSwitchReason Reason { get; } = reason; }
    public delegate void SessionSwitchEventHandler(object sender, SessionSwitchEventArgs e);

    public static class SystemEvents
    {
        public static event PowerModeChangedEventHandler? PowerModeChanged;
        public static event SessionSwitchEventHandler? SessionSwitch;
        public static event EventHandler? DisplaySettingsChanged;
        public static event EventHandler? TimeChanged;

        internal static readonly object Sender = new();

        internal static void OnMessage(int msg, IntPtr w)
        {
            switch (msg)
            {
                case 0x001A: // WM_SETTINGCHANGE
                    System.Windows.SystemParameters.SettingChanged();
                    TaskIsland.App.App.WindowsPreferenceChanged();
                    break;
                case 0x031A: TaskIsland.App.App.WindowsPreferenceChanged(); break;                                       // WM_THEMECHANGED
                case 0x001E: TimeChanged?.Invoke(Sender, EventArgs.Empty); break;                                       // WM_TIMECHANGE
                case 0x007E: DisplaySettingsChanged?.Invoke(Sender, EventArgs.Empty); break;                            // WM_DISPLAYCHANGE
                case 0x0218 when w == 0x000A: PowerModeChanged?.Invoke(Sender, new(PowerModes.StatusChange)); break;    // WM_POWERBROADCAST, battery saver
                case 0x02B1: SessionSwitch?.Invoke(Sender, new((SessionSwitchReason)(int)w)); break;                    // WM_WTSSESSION_CHANGE
            }
        }
    }

    public abstract class FileDialog
    {
        public string Title { get; set; } = "";
        public string Filter { get; set; } = "";
        public string FileName { get; set; } = "";
        public string InitialDirectory { get; set; } = "";
        public string DefaultExt { get; set; } = "";
        public bool AddExtension { get; set; }
        public bool CheckFileExists { get; set; }
        protected abstract string Kind { get; }

        public bool? ShowDialog(System.Windows.Window? owner = null)
        {
            var a = Host.Ask(new JsonObject
            {
                ["ask"] = Kind, ["title"] = Title, ["filter"] = Filter, ["name"] = FileName, ["folder"] = InitialDirectory, ["ext"] = DefaultExt,
            });
            if (a["path"]?.GetValue<string>() is not { } path) return false;
            FileName = path;
            return true;
        }
    }
    public sealed class SaveFileDialog : FileDialog { protected override string Kind => "save_file"; }
    public sealed class OpenFileDialog : FileDialog { protected override string Kind => "open_file"; }
}

namespace TaskIsland.App
{
    public sealed class App : System.Windows.Application
    {
        public static bool TestRoot { get; set; }
        public TaskIsland.Core.Models.AppSettings? Settings { get; set; }

        /// <summary>The light theme is in use (also resolves "System").</summary>
        public bool IsLightTheme { get; private set; }

        public void ApplyTheme(TaskIsland.Core.Models.ThemeMode mode)
        {
            IsLightTheme = mode == TaskIsland.Core.Models.ThemeMode.Light
                || (mode == TaskIsland.Core.Models.ThemeMode.System && WindowsUsesLightTheme());
            var accent = Settings?.AccentSource ?? TaskIsland.Core.Models.AccentSource.Default;
            Logging.FileLogger.Info($"theme applied: {(IsLightTheme ? "Light" : "Dark")} (setting {mode}), accent {accent}");
            Appearance();
        }

        private bool _willFollow;

        /// <summary>
        /// As <c>OnWindowsPreferenceChanged</c> in App.xaml.cs: follow Windows when the setting says "System" or "Windows
        /// accent". One change of colours is several messages; they are answered once. Rust reads the accent itself.
        /// </summary>
        internal static void WindowsPreferenceChanged()
        {
            var app = (App)Current;
            if (app._willFollow) return;
            app._willFollow = true;
            Host.Post(() =>
            {
                app._willFollow = false;
                if (app.Settings is not { } s) return;
                if (s.Theme != TaskIsland.Core.Models.ThemeMode.System && s.AccentSource != TaskIsland.Core.Models.AccentSource.Windows) return;
                Logging.FileLogger.Info("Windows theme or accent changed: re-applying");
                app.ApplyTheme(s.Theme);
            });
        }

        /// <summary>Accent source or row size changed: Rust reads them from the event and draws again.</summary>
        public void ApplyAppearance()
        {
            if (Settings is not { } s) return;
            Logging.FileLogger.Info($"appearance applied: density {s.Density}, accent {s.AccentSource}");
            Appearance();
        }

        private void Appearance() =>
            Host.Send(new JsonObject { ["ev"] = "appearance", ["light"] = IsLightTheme }.ToJsonString());

        public static void OpenFolder(string folder) => Host.Send(new JsonObject { ["ev"] = "open_folder", ["path"] = folder }.ToJsonString());

        private static bool WindowsUsesLightTheme()
        {
            try
            {
                using var key = global::Microsoft.Win32.Registry.CurrentUser.OpenSubKey(@"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize");
                return key?.GetValue("AppsUseLightTheme") is int v && v != 0;
            }
            catch
            {
                return false;
            }
        }
    }

    /// <summary>
    /// A native DLL has no entry assembly, so the linked files would read version 0.0.0 and the update check would always
    /// find "an update". This name is found before System.Reflection.Assembly and gives them the program's version.
    /// </summary>
    public sealed class Assembly
    {
        public static string Version { get; set; } = "";
        public static Assembly GetEntryAssembly() => new();
        public string Location => Environment.ProcessPath ?? "";
        public T? GetCustomAttribute<T>() where T : Attribute =>
            new System.Reflection.AssemblyInformationalVersionAttribute(Version) as T;
    }
}

namespace TaskIsland.App.Controls
{
    public static class IslandHost
    {
        public const double HostWidth = 452;
        public const double CompactScale = 0.8;
    }
}

namespace TaskIsland.App.Services
{
    public sealed class TrayIconService
    {
        private Action? _onClick;

        public void ShowBalloon(TaskIsland.Core.Services.ReminderNotice notice, Action onClick)
        {
            _onClick = onClick;
            Host.Send(new JsonObject { ["ev"] = "notify", ["title"] = notice.Title, ["text"] = notice.Text }.ToJsonString());
        }

        public void Clicked() => _onClick?.Invoke();

        public void EnsureVisible(bool force) => Host.Send(new JsonObject { ["ev"] = "tray", ["force"] = force }.ToJsonString());
    }
}

namespace TaskIsland.App.Views
{
    using System.Windows;

    /// <summary>What the logic may ask of the island window. Its state comes from Rust with the command "window_state".</summary>
    public sealed class IslandWindow(IntPtr hwnd) : Window
    {
        public IntPtr Hwnd { get; } = hwnd;
        public System.Windows.Threading.Dispatcher Dispatcher { get; } = new();
        public bool IsVisible { get; set; }
        public bool IsPaused { get; set; }
        public bool IsUserHidden { get; set; }
        public bool IsFullScreenHidden { get; set; }
        public bool IsExpanded { get; set; }

        /// <summary>Tray "Pause visibility": hidden, and no automatic event shows it until Resume.</summary>
        public void TogglePause()
        {
            IsPaused = !IsPaused;
            if (!IsPaused) IsUserHidden = false;
            Logging.FileLogger.Info(IsPaused ? "visibility paused" : "visibility resumed");
            Do(IsPaused ? "pause" : "resume");
        }

        // Each pill that was accepted, until it is clicked or said elsewhere: one may wait behind another.
        private readonly Dictionary<int, (TaskIsland.Core.Services.ReminderNotice Notice, IReadOnlyList<PillAction> Actions)> _alerts = [];
        private int _lastAlert;

        public sealed record PillAction(string Text, string Name, Func<Task> Run, bool Primary = false);

        /// <summary>A queued reminder pill that is now said by the panel instead.</summary>
        public event Action<TaskIsland.Core.Services.ReminderNotice, IReadOnlyList<PillAction>>? AlertHandedToPanel;

        /// <summary>The setting "Show reminders on the island".</summary>
        public Func<bool> PillWanted { get; set; } = () => true;

        /// <summary>Offers the reminder to the island as a pill. The answer comes from Rust's window state, at once.</summary>
        public bool ShowReminderAlert(TaskIsland.Core.Services.ReminderNotice notice, IReadOnlyList<PillAction>? actions = null)
        {
            if (!PillWanted()) return false;
            var buttons = new JsonArray();
            foreach (var a in actions ?? [])
                buttons.Add((JsonNode)new JsonObject { ["text"] = a.Text, ["name"] = a.Name, ["primary"] = a.Primary });
            int id = ++_lastAlert;
            var answer = Host.Ask(new JsonObject
            {
                ["ask"] = "alert", ["id"] = id, ["title"] = notice.Title, ["text"] = notice.PillText, ["list"] = notice.ListId,
                ["early"] = notice.Early, ["buttons"] = buttons,
            });
            if (answer["shown"]?.GetValue<bool>() != true) return false;
            _alerts[id] = (notice, actions ?? []);
            foreach (var old in _alerts.Keys.Where(k => k <= id - 16).ToList()) _alerts.Remove(old);
            return true;
        }

        public void RunAlertAction(int alert, int index)
        {
            if (_alerts.TryGetValue(alert, out var a) && index >= 0 && index < a.Actions.Count)
            {
                _alerts.Remove(alert);
                _ = a.Actions[index].Run();
            }
            else Logging.FileLogger.Warn($"no reminder button {alert}/{index}");
        }

        public void HandOverAlert(int alert)
        {
            if (_alerts.Remove(alert, out var a)) AlertHandedToPanel?.Invoke(a.Notice, a.Actions);
        }

        public void PulseReminder() => Do("pulse");
        public void OpenFromOutside() => Host.Send(new JsonObject { ["ev"] = "open" }.ToJsonString());
        public void Toggle() => Do("toggle");
        public void Collapse() => Do("collapse");
        public void AutoShow() => Do("auto_show");
        public void Reposition() => Do("reposition");
        public void ReapplyWindowStyles() => Do("styles");
        public void ApplyLookSettings() => Do("look");
        public void ApplyAlwaysShow() => Do("always_show");
        public void SetFullScreen(bool on)
        {
            IsFullScreenHidden = on;
            Do(on ? "full_screen_on" : "full_screen_off");
        }

        private static void Do(string what) => Host.Send(new JsonObject { ["ev"] = "window", ["do"] = what }.ToJsonString());
    }

    public enum DialogButtonKind { Normal, Primary, Danger }
    public sealed record DialogButton(string Text, DialogButtonKind Kind = DialogButtonKind.Normal, bool IsCancel = false);

    public static class DialogWindow
    {
        /// <summary>Checks a list name while the "New list" dialog is open (query "list_name").</summary>
        public static Func<string, string?>? NameCheck { get; private set; }

        public static bool Confirm(Window? owner, string title, string message, string confirmText, bool destructive = false) =>
            Host.Ask(new JsonObject { ["ask"] = "confirm", ["title"] = title, ["message"] = message, ["button"] = confirmText, ["danger"] = destructive })
                ["ok"]!.GetValue<bool>();

        public static void Info(Window? owner, string title, string message) =>
            Host.Ask(new JsonObject { ["ask"] = "info", ["title"] = title, ["message"] = message });

        /// <summary>The index of the clicked button, or -1 for Cancel, Esc and ✕.</summary>
        public static int Choose(Window? owner, string title, string message, params DialogButton[] choices)
        {
            var buttons = new JsonArray();
            foreach (var c in choices) buttons.Add((JsonNode)new JsonObject { ["text"] = c.Text, ["kind"] = c.Kind.ToString() });
            return Host.Ask(new JsonObject { ["ask"] = "choose", ["title"] = title, ["message"] = message, ["buttons"] = buttons })
                ["index"]!.GetValue<int>();
        }

        public static (string Name, string Color)? EditList(Window? owner, string title, string confirmText, string name, string color,
            Func<string, string?> validate)
        {
            NameCheck = validate;
            try
            {
                var a = Host.Ask(new JsonObject { ["ask"] = "edit_list", ["title"] = title, ["button"] = confirmText, ["name"] = name, ["color"] = color });
                return a["ok"]!.GetValue<bool>() ? (a["name"]!.GetValue<string>(), a["color"]!.GetValue<string>()) : null;
            }
            finally { NameCheck = null; }
        }

        public static (bool Confirmed, long? MoveTo) DeleteList(Window? owner, string listName, int taskCount,
            IReadOnlyList<(long Id, string Name)> others)
        {
            var lists = new JsonArray();
            foreach (var l in others) lists.Add((JsonNode)new JsonObject { ["id"] = l.Id, ["name"] = l.Name });
            var a = Host.Ask(new JsonObject { ["ask"] = "delete_list", ["name"] = listName, ["count"] = taskCount, ["lists"] = lists });
            return (a["ok"]!.GetValue<bool>(), a["move_to"]?.GetValue<long>());
        }
    }
}
