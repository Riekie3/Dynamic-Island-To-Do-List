using System.ComponentModel;
using System.Windows;
using System.Windows.Automation;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Threading;
using TaskIsland.App.Controls;
using TaskIsland.App.Logging;
using TaskIsland.App.Services;
using TaskIsland.App.ViewModels;
using TaskIsland.Core.Mascot;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;
using TaskIsland.Windows;

namespace TaskIsland.App.Views;

/// <summary>
/// The island window: Mini ↔ Reaction ↔ Info ↔ Panel (PLAN.md sections 6.2, 6.3, 6.8 and 7.1). Code-behind holds only
/// view concerns: window styles, the state machine that drives <see cref="IslandHost"/>, hover and focus.
/// The window is resized only while nothing moves: grown just before the expand, shrunk just after the collapse.
/// </summary>
public partial class IslandWindow : Window
{
    private const double MaxPanelHeight = 550;
    private static readonly TimeSpan InfoPeekDelay = TimeSpan.FromMilliseconds(600);
    private static readonly TimeSpan LegacyPeekDelay = TimeSpan.FromMilliseconds(400);

    private readonly IslandViewModel _vm;
    private readonly AppSettings _settings;
    private readonly MotionPolicy _motion;
    private readonly ReactionDirector _director;
    private readonly EfficiencyMode _efficiency;
    private readonly IslandPositioner _positioner;
    private readonly ISettingsStore _store;
    private readonly FocusService _focus;
    private FaceRig? _focusFace;
    private bool _focusShown;                      // the notch is drawn as the focus pill
    private bool _focusHover;                      // ... in its bigger hover size, with the buttons
    private bool _focusPausedShown;                // the buttons were built for this pause state
    private readonly FaceRig _face = new();
    private readonly DispatcherTimer _peekTimer, _alertTimer, _tuckTimer, _autoCollapseTimer;
    private readonly TranslateTransform _tuckSlide = new();
    private bool _tucked;                          // AlwaysShowNotch off: the notch is slid up to a 6 px sliver
    private PanelView? _panel;
    private IntPtr _hwnd;
    private bool _hovering, _expanded, _peeking, _allowClose;
    private bool _windowLarge;                    // the window currently has the expanded size
    private bool _openUp;                         // the open panel grows upwards from the pill
    private double _windowWidth = IslandPositioner.WidthDip; // wider only while a wide reminder pill shows
    private bool _userHidden, _paused, _fullScreen; // reasons the notch is hidden (PLAN.md sections 7.4 and 7.5)
    private DateTime _lastAutoCollapse = DateTime.MinValue;
    private ReminderNotice? _alert;                // the widening reminder pill is showing (PLAN.md section 7.9)
    private bool _alertHeld;                       // 5 s are over but the mouse is on it
    private static readonly TimeSpan AlertTime = TimeSpan.FromSeconds(5);
    private static readonly TimeSpan AlertTimeWithButtons = TimeSpan.FromSeconds(10);
    private readonly Queue<(ReminderNotice Notice, IReadOnlyList<PillAction> Actions)> _alertQueue = new();

    /// <summary>A button on the reminder (or focus) pill: the text on it, its accessible name and what it does.</summary>
    public sealed record PillAction(string Text, string Name, Func<Task> Run, bool Primary = false);

    /// <summary>
    /// The panel opened while more reminders were waiting behind the one on the pill (the mouse was on it): they go to the
    /// panel's reminder bar instead.
    /// </summary>
    public event Action<ReminderNotice, IReadOnlyList<PillAction>>? AlertHandedToPanel;

    public IslandWindow(IslandViewModel vm, AppSettings settings, MotionPolicy motion, ReactionDirector director,
        EfficiencyMode efficiency, IslandPositioner positioner, ISettingsStore store, FocusService focus)
    {
        _vm = vm;
        _focus = focus;
        _settings = settings;
        _store = store;
        _motion = motion;
        _director = director;
        _efficiency = efficiency;
        _positioner = positioner;
        InitializeComponent();
        DataContext = vm;

        Host.Face = _face;
        Host.PanelOpacity = settings.PanelOpacity;
        // Refined by the first Reposition once a monitor is known; this keeps the initial paint a top notch when at the
        // top edge and a round pill otherwise.
        Host.Edge = settings.TopMargin == 0 ? IslandEdge.Top : IslandEdge.None;
        Host.SetMascotLook(settings.MascotEnabled);
        Host.MouseEnter += OnHostMouseEnter;
        Host.MouseLeave += OnHostMouseLeave;
        Host.MouseLeftButtonUp += OnHostClick;
        Host.PreviewMouseLeftButtonDown += OnPlacePress;
        Host.PreviewMouseMove += OnPlaceMove;
        Host.PreviewMouseLeftButtonUp += OnPlaceRelease;
        Host.LostMouseCapture += OnPlaceCaptureLost;

        _peekTimer = new DispatcherTimer(DispatcherPriority.Normal);
        _peekTimer.Tick += (_, _) => { _peekTimer.Stop(); StartPeek(); };

        _alertTimer = new DispatcherTimer(DispatcherPriority.Normal) { Interval = AlertTime };
        _alertTimer.Tick += (_, _) =>
        {
            _alertTimer.Stop();
            if (_hovering) _alertHeld = true; // hover keeps it open until the mouse leaves
            else EndAlert();
        };

        // AlwaysShowNotch off (PLAN.md section 5): after 500 ms with the mouse away the notch slides up to a 6 px sliver and
        // comes back when the mouse touches it. A one-shot timer; nothing runs while AlwaysShowNotch is on.
        _tuckTimer = new DispatcherTimer(DispatcherPriority.Normal) { Interval = TimeSpan.FromMilliseconds(500) };
        _tuckTimer.Tick += (_, _) => { _tuckTimer.Stop(); if (WantsTuck()) SlideTo(tucked: true); };
        Host.RenderTransform = _tuckSlide;

        // AutoCollapseSeconds (PLAN.md section 5): one-shot while the panel is open.
        _autoCollapseTimer = new DispatcherTimer(DispatcherPriority.Normal);
        _autoCollapseTimer.Tick += (_, _) => OnAutoCollapseTick();

        director.ReactionStarted += OnReactionStarted;
        director.ReactionEnded += OnReactionEnded;
        director.SleepyChanged += OnSleepyChanged;
        director.LifeTick += OnLifeTick;
        vm.PropertyChanged += OnVmChanged;
        focus.Changed += OnFocusChanged;
        vm.FocusStarted += () => { if (_expanded) Collapse(); };

        SourceInitialized += OnSourceInitialized;
        Deactivated += (_, _) =>
        {
            // A calendar popup is a window of its own: opening it is not a click outside.
            if (_expanded && _settings.CollapseOnClickOutside && !IsDemo && _panel is not { IsPopupOpen: true })
            {
                _lastAutoCollapse = DateTime.UtcNow;
                Collapse();
            }
        };
        IsVisibleChanged += (_, _) => director.SetSuppressed(Suppression.Hidden, !IsVisible);
    }

    public bool IsExpanded => _expanded;
    public IntPtr Hwnd => _hwnd;
    public bool IsUserHidden => _userHidden;
    public bool IsPaused => _paused;
    public bool IsFullScreenHidden => _fullScreen;

    /// <summary>Show/Hide, Pause or full-screen changed (the tray updates its icon and menu).</summary>
    public event Action? VisibilityStateChanged;

    // ---- Windows integration (PLAN.md section 7): visibility, toggles, placement ----

    /// <summary>Tray "Show / Hide": hides the notch now. Automatic events (wake, full-screen end) may show it again.</summary>
    public void SetUserHidden(bool hidden)
    {
        _userHidden = hidden;
        FileLogger.Info($"notch {(hidden ? "hidden" : "shown")} by the user");
        if (hidden && _expanded) Collapse();
        ApplyVisibility();
    }

    /// <summary>Tray "Pause visibility": hidden, and no automatic event shows it until Resume.</summary>
    public void SetPaused(bool paused)
    {
        _paused = paused;
        if (!paused) _userHidden = false;
        FileLogger.Info(paused ? "visibility paused" : "visibility resumed");
        if (paused && _expanded) Collapse();
        ApplyVisibility();
    }

    /// <summary>A full-screen app on the island's monitor started or ended (only when HideInFullScreen is on).</summary>
    public void SetFullScreen(bool fullScreen)
    {
        if (_fullScreen == fullScreen) return;
        _fullScreen = fullScreen;
        _director.SetSuppressed(Suppression.FullScreen, fullScreen);
        FileLogger.Info(fullScreen ? "full-screen app: notch hidden" : "full-screen ended: notch back");
        if (!fullScreen && !_paused) _userHidden = false; // an automatic event may show it again
        ApplyVisibility();
    }

    /// <summary>Wake/unlock with RestoreAfterWake: show the notch unless paused or covered by a full-screen app.</summary>
    public void AutoShow()
    {
        if (_paused) return;
        _userHidden = false;
        ApplyVisibility();
    }

    /// <summary>
    /// The window is visible while the panel is open or when nothing hides the notch. Opening the panel from the tray,
    /// the hotkey or a second launch always works; when it collapses, the notch hides again if a reason is still set.
    /// </summary>
    private void ApplyVisibility()
    {
        bool show = _expanded || !(_userHidden || _paused || _fullScreen);
        if (show && !IsVisible)
        {
            Show();
            if (_hwnd != IntPtr.Zero) WindowStyler.ReassertTopmost(_hwnd);
        }
        else if (!show && IsVisible)
        {
            Hide();
        }
        VisibilityStateChanged?.Invoke();
    }

    /// <summary>Tray Open, double-click, the hotkey and a second launch: show the window if needed, then expand.</summary>
    public void OpenFromOutside()
    {
        if (!IsVisible) Show();
        if (_expanded)
        {
            WindowStyler.BringToForeground(_hwnd);
            _panel?.FocusQuickAdd();
            return;
        }
        Expand();
    }

    /// <summary>Global hotkey: toggle.</summary>
    public void Toggle()
    {
        if (_expanded) Collapse();
        else OpenFromOutside();
    }

    /// <summary>
    /// Tray left-click: toggle. Clicking the tray while the panel is open first takes the focus away, which already
    /// collapsed it (click outside), so that click must not open it again.
    /// </summary>
    public void ToggleFromTray()
    {
        if (_expanded) { Collapse(); return; }
        if (DateTime.UtcNow - _lastAutoCollapse < TimeSpan.FromMilliseconds(500)) return;
        OpenFromOutside();
    }

    /// <summary>Moves the window to its place on the chosen monitor (also after DPI, display and wake changes).</summary>
    public void Reposition()
    {
        if (_hwnd == IntPtr.Zero) return;
        // A display or DPI change while the panel is open may move it to another monitor: re-pick the opening side.
        if (_windowLarge) _openUp = _positioner.ShouldOpenUp(MaxPanelHeight);
        var p = _positioner.Compute(_windowLarge, _openUp, _windowWidth);
        if (p is null) return;
        ApplyPlacement(p, _windowLarge);
        IslandPositioner.Place(_hwnd, p);
    }

    /// <summary>
    /// Gives the host the shape and anchor of a placement (flat edge, bottom-up panel, compact centre) before the window
    /// is moved, so the island never jumps between the old and new layout.
    /// </summary>
    private void ApplyPlacement(Placement p, bool expanded)
    {
        Host.SetHostHeight(expanded ? IslandPositioner.ExpandedHeightDip : IslandPositioner.CollapsedHeightDip);
        Host.Edge = p.Pill.Edge;
        Host.BottomAnchored = p.Window.BottomAnchored;
        Host.CompactCentre = p.Window.CompactCentreDip;
    }

    /// <summary>After wake, display change or an Explorer restart: our window styles and topmost again.</summary>
    public void ReapplyWindowStyles()
    {
        if (_hwnd == IntPtr.Zero) return;
        WindowStyler.ApplyIslandStyles(_hwnd);
        if (_expanded) WindowStyler.SetNoActivate(_hwnd, false);
        WindowStyler.ReassertTopmost(_hwnd);
    }

    // ---- AlwaysShowNotch off: the 6 px sliver ----

    private const double SliverHeight = 6;

    /// <summary>The notch may hide: setting off, panel closed, nothing hovering, no alert or face on screen.</summary>
    private bool WantsTuck() =>
        !_settings.AlwaysShowNotch && !_expanded && !_hovering && _alert is null && _director.Current is null && !FocusOn
        && Host.State is IslandState.Mini or IslandState.Info && !Host.IsAnimating;

    private void SlideTo(bool tucked)
    {
        if (_tucked == tucked) return;
        _tucked = tucked;
        // Tuck towards the edge the island is attached to, leaving a 6 px sliver; a floating pill slides up.
        double x = 0, y = 0;
        if (tucked)
        {
            var r = Host.IslandRect;
            double dx = Math.Max(0, r.Width - SliverHeight), dy = Math.Max(0, r.Height - SliverHeight);
            switch (Host.Edge)
            {
                case IslandEdge.Bottom: y = dy; break;
                case IslandEdge.Left: x = -dx; break;
                case IslandEdge.Right: x = dx; break;
                default: y = -dy; break;
            }
        }
        var d = _motion.IsReduced ? TimeSpan.Zero : TimeSpan.FromMilliseconds(160);
        var ease = tucked ? FluentEase.Accelerate : FluentEase.Decelerate;
        Anim.To(_tuckSlide, TranslateTransform.XProperty, x, d, ease);
        Anim.To(_tuckSlide, TranslateTransform.YProperty, y, d, ease);
        FileLogger.Info(tucked ? "notch tucked to a sliver" : "notch revealed");
    }

    /// <summary>Re-evaluates the sliver after anything that changes what is on screen. Costs nothing while the setting is on.</summary>
    private void RefreshTuck()
    {
        if (_settings.AlwaysShowNotch)
        {
            _tuckTimer.Stop();
            if (_tucked) SlideTo(tucked: false);
            return;
        }
        if (WantsTuck())
        {
            if (!_tucked && !_tuckTimer.IsEnabled) _tuckTimer.Start();
        }
        else
        {
            _tuckTimer.Stop();
            if (_tucked) SlideTo(tucked: false);
        }
    }

    /// <summary>Settings: AlwaysShowNotch changed.</summary>
    public void ApplyAlwaysShow()
    {
        if (!_settings.AlwaysShowNotch && !_expanded && !_hovering) _tuckTimer.Start();
        else RefreshTuck();
    }

    /// <summary>The notch is tucked away right now (tests read it from the log).</summary>
    public bool IsTucked => _tucked;

    // ---- AutoCollapseSeconds ----

    private void StartAutoCollapse()
    {
        _autoCollapseTimer.Stop();
        if (_settings.AutoCollapseSeconds <= 0 || IsDemo) return;
        _autoCollapseTimer.Interval = TimeSpan.FromSeconds(_settings.AutoCollapseSeconds);
        _autoCollapseTimer.Start();
    }

    /// <summary>Collapses only when the mouse is away and nobody is typing or editing; otherwise waits another full period.</summary>
    private void OnAutoCollapseTick()
    {
        _autoCollapseTimer.Stop();
        if (!_expanded) return;
        bool busy = IsMouseOver || _vm.HasOverlay || _vm.Editing is not null || _panel is { QuickAddHasText: true }
            || _panel is { IsPopupOpen: true };
        if (busy || _settings.AutoCollapseSeconds <= 0)
        {
            StartAutoCollapse();
            return;
        }
        FileLogger.Info($"auto-collapse after {_settings.AutoCollapseSeconds} s");
        Collapse();
    }

    // ---- reminder pill alert (PLAN.md section 7.9) ----

    public bool IsAlerting => _alert is not null;
    public string? AlertContent => _alert?.PillText;
    /// <summary>Current island width in design units (tests read it from the log).</summary>
    public double IslandWidth => Host.IslandRect.Width / IslandHost.CompactScale;

    /// <summary>
    /// The collapsed island widens to show "⏰ title" with the list colour dot, holds 5 s (longer while the mouse is on it)
    /// and shrinks back; a click opens the task's list. Returns false (the caller then falls back to the face) when the setting
    /// is off, the panel is open or the island is hidden. Reduced motion: no tween, the text swaps in place.
    /// Width: <see cref="AppSettings.ReminderAlertWidthPercent"/> of the screen (the window widens for the alert and narrows
    /// again once the island has rested). With <see cref="AppSettings.ReminderBlink"/> a red border blinks around it
    /// (steady in reduced motion) instead of the accent pulse.
    /// </summary>
    public bool ShowReminderAlert(ReminderNotice notice, IReadOnlyList<PillAction>? actions = null)
    {
        if (!_settings.ReminderPillAlert || _expanded || !IsVisible || _userHidden || _paused || _fullScreen) return false;
        actions ??= [];
        // A second reminder while the mouse is on the first waits its turn; otherwise the newer one replaces the older.
        if (_alert is not null && _hovering)
        {
            _alertQueue.Enqueue((notice, actions));
            FileLogger.Info($"reminder pill alert queued: \"{notice.PillText}\"");
            return true;
        }
        _peekTimer.Stop();
        EndPeekVisual();
        _tuckTimer.Stop();
        if (_tucked) SlideTo(tucked: false);
        _director.End();
        _alert = notice;
        SyncInfoContent();
        _alertHeld = false;
        double w = AlertDesignWidth();
        SetWindowWidth(w * IslandHost.CompactScale);
        InfoGrid.Width = Math.Max(420, w);
        AlertText.Text = notice.PillText;
        AlertText.FontSize = w >= 600 ? 15 : 13;
        double h = BuildAlertButtons(actions, w);
        bool blink = _settings.ReminderBlink;
        if (blink) Host.StartAlertBorder(blink: !_motion.IsReduced);
        AlertDot.Fill = _vm.ReminderDotBrush(notice.ListId);
        InfoAlert.Visibility = Visibility.Visible;
        InfoAlert.Opacity = 1;
        Anim.Stop(InfoCount, OpacityProperty, 0);
        InfoCount.Opacity = 0;
        var morph = _motion.IsReduced ? TimeSpan.Zero : _motion.MorphExpand;
        string border = !blink ? "" : _motion.IsReduced ? ", red border steady" : ", red border blinking";
        FileLogger.Info($"reminder pill alert: \"{notice.PillText}\" width {w:0}" +
            $" ({_settings.ReminderAlertWidthPercent}% setting, window {_windowWidth:0}){border}");
        Host.AnimateTo(IslandState.Info, w, h, morph, FluentEase.Decelerate, () =>
        {
            if (_alert == notice && !blink) PulseReminder();
        });
        AutomationProperties.SetName(Host, "TaskIsland reminder: " + notice.PillText);
        _alertTimer.Stop();
        _alertTimer.Interval = actions.Count > 0 ? AlertTimeWithButtons : AlertTime;
        _alertTimer.Start();
        return true;
    }

    /// <summary>
    /// Puts the buttons on the pill and returns the island height in design units: 36 without buttons, 56 with one row
    /// (dot, text, buttons), 72 with two (text above, buttons below) when the text would get less than 120 units.
    /// </summary>
    private double BuildAlertButtons(IReadOnlyList<PillAction> actions, double width)
    {
        AlertButtons.Children.Clear();
        if (actions.Count == 0)
        {
            AlertButtons.Visibility = Visibility.Collapsed;
            InfoAlert.ClearValue(WidthProperty);
            InfoGrid.Height = 36;
            AlertText.MaxWidth = width - 40;
            ArrangeAlert(twoRows: false);
            return 36;
        }
        foreach (var a in actions)
        {
            var action = a;
            var button = new System.Windows.Controls.Button
            {
                Content = action.Text,
                Style = (Style)FindResource(action.Primary ? "PillButtonPrimary" : "PillButton"),
                Focusable = false,
            };
            AutomationProperties.SetName(button, action.Name);
            button.Click += (_, e) => { e.Handled = true; _ = RunAlertActionAsync(action); };
            AlertButtons.Children.Add(button);
        }
        AlertButtons.Visibility = Visibility.Visible;
        double inner = Math.Max(300, width - 28);
        InfoAlert.Width = inner;
        AlertButtons.MaxWidth = inner;
        AlertButtons.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        double textRoom = inner - 7 - 8 - AlertButtons.DesiredSize.Width - 10;   // dot, gap, buttons, gap
        bool twoRows = textRoom < 120;
        ArrangeAlert(twoRows);
        AlertText.MaxWidth = double.PositiveInfinity;
        double h = twoRows ? 72 : 56;
        InfoGrid.Height = h;
        return h;
    }

    private void ArrangeAlert(bool twoRows)
    {
        if (twoRows)
        {
            System.Windows.Controls.Grid.SetRow(AlertButtons, 1);
            System.Windows.Controls.Grid.SetColumn(AlertButtons, 0);
            System.Windows.Controls.Grid.SetColumnSpan(AlertButtons, 3);
            AlertButtons.HorizontalAlignment = HorizontalAlignment.Center;
            AlertButtons.Margin = new Thickness(0, 8, 0, 0);
        }
        else
        {
            System.Windows.Controls.Grid.SetRow(AlertButtons, 0);
            System.Windows.Controls.Grid.SetColumn(AlertButtons, 2);
            System.Windows.Controls.Grid.SetColumnSpan(AlertButtons, 1);
            AlertButtons.HorizontalAlignment = HorizontalAlignment.Right;
            AlertButtons.Margin = new Thickness(10, 0, 0, 0);
        }
    }

    /// <summary>A button was pressed: the pill goes back to rest first, then the action runs.</summary>
    private async Task RunAlertActionAsync(PillAction action)
    {
        FileLogger.Info($"reminder pill button: {action.Name}");
        EndAlert();
        try { await action.Run(); }
        catch (Exception ex) { FileLogger.Error($"reminder pill button \"{action.Name}\" failed", ex); }
    }

    /// <summary>Back to the resting notch. <paramref name="settle"/> false: the panel is about to open, so nothing animates here.</summary>
    private void EndAlert(bool settle = true)
    {
        if (_alert is null) return;
        _alert = null;
        SyncInfoContent();
        _alertHeld = false;
        _alertTimer.Stop();
        InfoAlert.Visibility = Visibility.Collapsed;
        InfoAlert.Opacity = 0;
        Anim.Stop(InfoCount, OpacityProperty, 1);
        InfoCount.Opacity = 1;
        InfoGrid.Width = 420;
        InfoGrid.Height = 36;                    // the pill was taller while it had buttons
        InfoAlert.ClearValue(WidthProperty);
        AlertButtons.Children.Clear();
        AlertButtons.Visibility = Visibility.Collapsed;
        Host.StopAlertBorder();
        FileLogger.Info("reminder pill alert ended");
        if (!settle)
        {
            // The panel is opening: reminders that were waiting go to its reminder bar.
            while (_alertQueue.Count > 0)
            {
                var (n, a) = _alertQueue.Dequeue();
                AlertHandedToPanel?.Invoke(n, a);
            }
            return;
        }
        if (!_expanded && _alertQueue.Count > 0)
        {
            var (next, nextActions) = _alertQueue.Dequeue();
            if (ShowReminderAlert(next, nextActions)) return;
        }
        if (settle && !_expanded) GoResting(animate: true);
    }

    /// <summary>Reminder pill width in design units (the island draws them at <see cref="IslandHost.CompactScale"/>).</summary>
    private double AlertDesignWidth()
    {
        double compact = Math.Min(_settings.NotchWidth + 200, 420);
        var m = _positioner.Monitor;
        if (m is null || _settings.ReminderAlertWidthPercent <= 0) return compact;
        var edge = _positioner.LastPlacement?.Pill.Edge ?? IslandEdge.None;
        double dip = IslandPlacement.AlertWidthDip(IslandPositioner.Bounds(m), m.Scale, _settings.ReminderAlertWidthPercent,
            _settings.HorizontalOffset, IslandPositioner.PanelWidthDip, compact * IslandHost.CompactScale, edge);
        return Math.Round(dip / IslandHost.CompactScale);
    }

    /// <summary>
    /// Window (and host) width for an island this wide on screen: the usual width, or more for a wide reminder pill, with
    /// room for the red glow (or for the accent pulse, which grows the ring by 12 %), at most the monitor width.
    /// </summary>
    private void SetWindowWidth(double islandDip)
    {
        double need = _settings.ReminderBlink ? islandDip + 24 : islandDip * 1.12 + 24;
        double w = Math.Max(IslandPositioner.WidthDip, Math.Ceiling(need));
        if (_positioner.Monitor is { } m && m.Scale > 0)
            w = Math.Max(IslandPositioner.WidthDip, Math.Min(w, Math.Floor(m.Width / m.Scale)));
        if (Math.Abs(w - _windowWidth) < 0.5) return;
        bool growing = w > _windowWidth;
        _windowWidth = w;
        // Growing: window first, so the island never draws past it. Narrowing: island host first.
        if (!growing) Host.SetHostWidth(w);
        if (_hwnd != IntPtr.Zero) Reposition();
        if (growing) Host.SetHostWidth(w);
        FileLogger.Info($"window width {w:0}");
    }

    /// <summary>Back to the usual width once nothing wide is on screen.</summary>
    private void RestoreWindowWidth()
    {
        if (_alert is null) SetWindowWidth(0);
    }

    /// <summary>Reminder: an accent ring pulses twice around the island (none in reduced motion: the overdue dot shows).</summary>
    public void PulseReminder()
    {
        if (_expanded || !IsVisible || _motion.IsReduced) return;
        FileLogger.Info("reminder pulse on the island");
        Host.Pulse(TimeSpan.FromMilliseconds(600), 2);
    }

    /// <summary>Lets Exit close the window; otherwise Alt+F4 only collapses.</summary>
    public void AllowClose() => _allowClose = true;

    private void OnSourceInitialized(object? sender, EventArgs e)
    {
        _hwnd = new WindowInteropHelper(this).Handle;
        WindowStyler.ApplyIslandStyles(_hwnd);
        Reposition();
        HwndSource.FromHwnd(_hwnd)?.AddHook(WndProc);
        GoResting(animate: false);
#if DEBUG
        RegisterDebugHotkeys();
#endif
    }

    // ---- states ----

    private bool Mascot => _settings.MascotEnabled;

    /// <summary>Collapsed resting state: the focus pill while a session runs, else the Mini notch (or the classic info pill when the mascot is off).</summary>
    private void GoResting(bool animate)
    {
        DebugLog($"GoResting from {Host.State} hovering={_hovering}");
        AutomationProperties.SetName(Host, RestingName());
        AnimateToRest(animate, animate ? _motion.MorphCollapse : TimeSpan.Zero, faceAnimate: animate);
    }

    /// <summary>
    /// The one place that chooses what the collapsed island looks like (GoResting and Collapse both use it): the focus pill while a
    /// session runs, otherwise the Mini notch, or the classic pill when the mascot is off.
    /// </summary>
    private void AnimateToRest(bool animate, TimeSpan d, bool faceAnimate, Action? done = null)
    {
        done ??= Rested;
        SyncInfoContent();
        if (FocusOn)
        {
            EndPeekVisual();
            var (fw, fh) = ApplyFocusLayout(hover: _hovering && !_expanded);
            Host.AnimateTo(IslandState.Info, fw, fh, d, FluentEase.Accelerate, done);
            return;
        }
        if (!Mascot)
        {
            EndPeekVisual();
            Host.AnimateTo(IslandState.Info, _settings.NotchWidth, 36, d, FluentEase.Accelerate, done);
            return;
        }
        _face.ShowMini(_director.IsSleepy, faceAnimate, d);
        Host.AnimateTo(IslandState.Mini, 120, 32, d, FluentEase.Accelerate, done);
    }

    private string RestingName() => FocusOn ? FocusName() : "TaskIsland: " + _vm.PillText;

    private void Rested()
    {
        if (!_expanded) RestoreWindowWidth();
        RefreshTuck();
        if (!_hovering && !_expanded) _efficiency.ScheduleOn();
        if (_panel is null)
            Dispatcher.BeginInvoke(PrewarmPanel, DispatcherPriority.ApplicationIdle);
    }

    /// <summary>
    /// Builds and lays out the panel once while the island is resting, so the first expand animates instead of
    /// freezing ~0.2 s on template creation and first layout. The panel stays Collapsed (no layout, rendering or
    /// hit testing) until it is opened. Deviation from "created on first expand" is logged in DEVLOG.
    /// </summary>
    private void PrewarmPanel()
    {
        if (_panel is not null || _expanded || Host.IsAnimating) return;
        var sw = System.Diagnostics.Stopwatch.StartNew();
        EnsurePanel();
        _panel!.Opacity = 0;
        _panel.Visibility = Visibility.Visible;
        _panel.Measure(new Size(IslandPositioner.PanelWidthDip, MaxPanelHeight));
        _panel.Visibility = Visibility.Collapsed;
        DebugLog($"prewarm {sw.ElapsedMilliseconds} ms");
    }

    private void GoInfo()
    {
        DebugLog("GoInfo");
        EndPeekVisual();
        if (FocusOn)
        {
            // Hovering the focus pill shows its buttons; never the count or the peek.
            SyncInfoContent();
            var (fw, fh) = ApplyFocusLayout(hover: true);
            Host.AnimateTo(IslandState.Info, fw, fh, _motion.MorphExpand, FluentEase.Decelerate);
            AutomationProperties.SetName(Host, FocusName());
            return;
        }
        Host.AnimateTo(IslandState.Info, _settings.NotchWidth, 36, _motion.MorphExpand, FluentEase.Decelerate);
        AutomationProperties.SetName(Host, "TaskIsland: " + _vm.PillText);
        if (_settings.PeekOnHover) RestartPeekTimer(InfoPeekDelay);
    }

    private void OnReactionStarted(Reaction r, bool onPanel)
    {
        DebugLog($"reaction {r} onPanel={onPanel}");
        if (_alert is not null && !onPanel) return; // the reminder pill has the notch for its 5 seconds
        if (onPanel)
        {
            _panel?.Face.Show(r, animate: true);
            return;
        }
        if (_expanded) return;
        _peekTimer.Stop();
        EndPeekVisual();
        _tuckTimer.Stop();
        if (_tucked) SlideTo(tucked: false);
        bool fromMini = Host.State == IslandState.Mini;
        if (Host.State != IslandState.Reaction)
            Host.AnimateTo(IslandState.Reaction, 232, 56, _motion.MorphExpand, FluentEase.Decelerate);
        _face.Show(r, animate: true, arrive: fromMini ? _motion.MorphExpand : TimeSpan.Zero);
        AutomationProperties.SetName(Host, ReactionRules.Describe(r));
    }

    private void OnReactionEnded(bool onPanel)
    {
        DebugLog($"reaction ended onPanel={onPanel} hovering={_hovering}");
        if (_alert is not null && !onPanel) return;
        if (onPanel)
        {
            _panel?.Face.Show(Reaction.Neutral, animate: true);
            return;
        }
        if (_expanded) return;
        if (_hovering) GoInfo();
        else GoResting(animate: true);
    }

    private void OnSleepyChanged(bool sleepy)
    {
        if (!_expanded && Host.State == IslandState.Mini && !Host.IsAnimating) _face.ShowMini(sleepy, animate: true);
    }

    /// <summary>Companion idle movement: only on a face that is on screen and still (never on the Info pill).</summary>
    private void OnLifeTick(LifeMove move, bool onPanel)
    {
        if (onPanel)
        {
            if (_expanded) _panel?.Face.PlayLife(move);
            return;
        }
        if (_expanded || Host.IsAnimating || Host.State is not (IslandState.Mini or IslandState.Reaction)) return;
        bool played = _face.PlayLife(move);
        DebugLog($"life {move} state={Host.State} played={played}");
    }

    // ---- hover, peek, click ----

    private void OnHostMouseEnter(object sender, MouseEventArgs e)
    {
        DebugLog($"enter state={Host.State}");
        if (_expanded) return;
        _hovering = true;
        _efficiency.Off();
        _director.NoteInteraction();
        _tuckTimer.Stop();
        if (_tucked) SlideTo(tucked: false);
        if (_alert is not null) return; // hover keeps the reminder pill open
        if (FocusOn)
        {
            if (Host.State != IslandState.Reaction) GoInfo();   // a face on screen finishes first (OnReactionEnded then comes back here)
            return;
        }
        if (!Mascot)
        {
            Host.SetHover(true);
            Nudge(2);
            if (_settings.PeekOnHover) RestartPeekTimer(LegacyPeekDelay);
            return;
        }
        if (Host.State == IslandState.Mini && _director.Current is null) _director.RequestHover();
    }

    private void OnHostMouseLeave(object sender, MouseEventArgs e)
    {
        DebugLog($"leave state={Host.State} pos={e.GetPosition(Host)}");
        if (_expanded) return;
        _hovering = false;
        _peekTimer.Stop();
        if (!_settings.AlwaysShowNotch && _alert is null) _tuckTimer.Start();
        if (_alert is not null)
        {
            if (_alertHeld) EndAlert();
            return;
        }
        if (FocusOn)
        {
            if (Host.State != IslandState.Reaction) GoResting(animate: true);
            return;
        }
        if (!Mascot)
        {
            Host.SetHover(false);
            Nudge(0);
            if (_peeking) GoResting(animate: true);
            else Rested();
            return;
        }
        if (Host.State == IslandState.Info) GoResting(animate: true);
    }

    private void OnHostClick(object sender, MouseButtonEventArgs e)
    {
        if (_expanded) return;
        e.Handled = true;
        _director.NoteInteraction();
        if (_alert is { } alert)
        {
            // A click on the reminder opens the panel on that task's list.
            EndAlert(settle: false);
            _vm.ShowList(alert.ListId);
            Expand();
            return;
        }
        // Clicking a face that popped up by itself makes it laugh; a second click (or any hover state) opens the panel.
        if (Mascot && Host.State == IslandState.Reaction && _director.Current is { } cur
            && !_director.CurrentIsHover && cur != Reaction.Laughing)
        {
            _director.Request(Reaction.Laughing);
            return;
        }
        Expand();
    }

    // ---- drag to place (docs/DRAG-PLACE-PLAN.md): the collapsed pill can go anywhere on the monitor ----

    private const double PlaceThresholdPx = 6;
    private const double DragSnapDip = 24; // a drop this close to an edge sticks to it
    private Point? _pressAt;          // screen pixels where the button went down on the pill
    private double _pressPillLeft, _pressPillTop; // resting pill (screen pixels) at the press
    private bool _placing;            // the pill is being carried
    private int _offsetBefore, _topBefore; // saved position before the drag, restored if the drag is cancelled
    private DateTime _lastExcited;

    public bool IsPlacing => _placing;

    private bool CanPlace => !_expanded && _alert is null && !_tucked && !_fullScreen && _hwnd != IntPtr.Zero
        && _positioner is { Monitor: not null, LastPlacement: not null };

    private void OnPlacePress(object sender, MouseButtonEventArgs e)
    {
        _pressAt = null;
        if (!CanPlace) return;
        // A press on a button of the pill (Snooze, Done, ...) belongs to the button: capturing the mouse here would kill it.
        if (e.OriginalSource is DependencyObject source && IsInsideButton(source)) return;
        var p = _positioner.LastPlacement!;
        _pressAt = Host.PointToScreen(e.GetPosition(Host));
        _pressPillLeft = p.Monitor.Left + p.Pill.LeftDip * p.Monitor.Scale;
        _pressPillTop = p.Monitor.Top + p.Pill.TopDip * p.Monitor.Scale;
        // Hold the mouse from the press on, so a quick flick that leaves the pill before the 6 px threshold still drags.
        Host.CaptureMouse();
    }

    private bool IsInsideButton(DependencyObject source)
    {
        for (DependencyObject? d = source; d is not null && !ReferenceEquals(d, Host); d = d is Visual or System.Windows.Media.Media3D.Visual3D
                 ? VisualTreeHelper.GetParent(d) : LogicalTreeHelper.GetParent(d))
            if (d is System.Windows.Controls.Primitives.ButtonBase) return true;
        return false;
    }

    private void OnPlaceMove(object sender, MouseEventArgs e)
    {
        if (_pressAt is not { } start) return;
        if (e.LeftButton != MouseButtonState.Pressed) { _pressAt = null; return; }
        var now = Host.PointToScreen(e.GetPosition(Host));
        double dx = now.X - start.X, dy = now.Y - start.Y;
        if (!_placing)
        {
            if (dx * dx + dy * dy < PlaceThresholdPx * PlaceThresholdPx || !CanPlace) return;
            BeginPlace();
        }
        var m = _positioner.Monitor!;
        var bounds = IslandPositioner.Bounds(m);
        var (restW, restH) = _positioner.RestingPill();
        // Drop the resting pill under the pointer, keep it on the monitor and stick it to a nearby edge.
        var pill = IslandPlacement.Snap(bounds, m.Scale, restW, restH,
            (_pressPillLeft + dx - m.Left) / m.Scale, (_pressPillTop + dy - m.Top) / m.Scale, DragSnapDip);
        var (offset, top) = IslandPlacement.OffsetsFor(bounds, m.Scale, pill);
        if (offset != _settings.HorizontalOffset || top != _settings.TopMargin)
        {
            _settings.HorizontalOffset = offset;
            _settings.TopMargin = top;
            Reposition(); // moves the window and changes the shape only: no layout, no resize
        }
        // Keep the excited face up while it is carried (restarting its hold at most every 400 ms).
        if (Mascot && DateTime.UtcNow - _lastExcited > TimeSpan.FromMilliseconds(400))
        {
            _lastExcited = DateTime.UtcNow;
            _director.Keep(Reaction.Excited);
        }
        e.Handled = true;
    }

    private void BeginPlace()
    {
        _offsetBefore = _settings.HorizontalOffset;
        _topBefore = _settings.TopMargin;
        _placing = true;
        _peekTimer.Stop();
        _director.NoteInteraction();
        if (!Host.IsMouseCaptured) Host.CaptureMouse();
        _lastExcited = DateTime.UtcNow;
        if (Mascot) _director.Request(Reaction.Excited);
        Hop(lift: true);
        FileLogger.Info("island drag started");
    }

    private void OnPlaceRelease(object sender, MouseButtonEventArgs e)
    {
        _pressAt = null;
        if (!_placing)
        {
            // A plain click: let go of the mouse after the click has been handled (OnHostClick opens the panel as before).
            if (Host.IsMouseCaptured) Dispatcher.BeginInvoke(() => { if (!_placing) Host.ReleaseMouseCapture(); });
            return;
        }
        e.Handled = true;      // a drag is not a click
        EndPlace(keep: true);
    }

    private void OnPlaceCaptureLost(object sender, MouseEventArgs e)
    {
        // Capture taken away (Alt+Tab, another window, a lock screen): put the pill back where it was.
        // Before the drag starts, a control inside the pill may take the capture; its moves still pass through the host.
        if (_placing && !Host.IsMouseCaptureWithin) EndPlace(keep: false);
    }

    private void EndPlace(bool keep)
    {
        _placing = false;
        _pressAt = null;
        if (Host.IsMouseCaptured) Host.ReleaseMouseCapture();
        if (!keep)
        {
            _settings.HorizontalOffset = _offsetBefore;
            _settings.TopMargin = _topBefore;
            Reposition();
            FileLogger.Info("island drag cancelled");
            return;
        }
        Hop(lift: false);
        if (Mascot) _director.Request(Reaction.Happy);
        int offset = _settings.HorizontalOffset, top = _settings.TopMargin;
        var edge = _positioner.LastPlacement?.Pill.Edge ?? IslandEdge.None;
        FileLogger.Info($"island moved: offset {offset}, top {top}, edge {edge} on {_positioner.Monitor?.DeviceName}");
        if (offset != _offsetBefore) _ = SavePlaceAsync(AppSettings.Keys.HorizontalOffset, offset);
        if (top != _topBefore) _ = SavePlaceAsync(AppSettings.Keys.TopMargin, top);
    }

    private async Task SavePlaceAsync(string key, int value)
    {
        try { await _store.SetAsync(key, value.ToString(System.Globalization.CultureInfo.InvariantCulture)); }
        catch (Exception ex) { FileLogger.Error("could not save the island position", ex); }
    }

    /// <summary>
    /// Pick-up: a quick dip; drop: a small bounce. Render-only (the slide transform), so it costs nothing at rest. Works with
    /// the face on or off; Reduced motion skips it.
    /// </summary>
    private void Hop(bool lift)
    {
        if (_motion.IsReduced) return;
        if (lift) Anim.Keys(_tuckSlide, TranslateTransform.YProperty, FluentEase.Decelerate, null, (0, 0), (90, 3), (180, 0));
        else Anim.Keys(_tuckSlide, TranslateTransform.YProperty, null, null, (0, 0), (80, 4), (170, -1), (260, 1), (340, 0));
    }

    private void RestartPeekTimer(TimeSpan delay)
    {
        _peekTimer.Stop();
        _peekTimer.Interval = delay;
        _peekTimer.Start();
    }

    /// <summary>Peek: the info pill widens and crossfades to the top task's title.</summary>
    private void StartPeek()
    {
        DebugLog($"StartPeek state={Host.State} hovering={_hovering}");
        // Never over a reminder pill: both draw their text in the same place.
        if (_expanded || _alert is not null || FocusOn || !_hovering || !_vm.HasTopTask || Host.State != IslandState.Info) return;
        _peeking = true;
        double w = Math.Min(_settings.NotchWidth + 140, 360);
        Host.AnimateTo(IslandState.Info, w, 36, _motion.Normal, FluentEase.Decelerate);
        InfoPeek.Visibility = Visibility.Visible;
        Anim.To(InfoCount, OpacityProperty, 0, _motion.Fast);
        Anim.To(InfoPeek, OpacityProperty, 1, _motion.Fast, delay: _motion.Fast / 2);
        AutomationProperties.SetName(Host, "TaskIsland: next task " + _vm.TopTaskTitle);
    }

    private void EndPeekVisual()
    {
        _peeking = false;
        Anim.Stop(InfoCount, OpacityProperty, 1);
        Anim.Stop(InfoPeek, OpacityProperty, 0);
        InfoPeek.Visibility = Visibility.Collapsed;
    }

    private void Nudge(double y) => Anim.To(ChevronNudge, TranslateTransform.YProperty, y, _motion.Fast, FluentEase.Decelerate);

    // ---- focus pill (docs/V1.2-BUILD.md, F5) ----

    /// <summary>A focus session is running: it is the resting look of the island.</summary>
    private bool FocusOn => _focus.IsActive;

    /// <summary>Shows the focus pill's content or the count, never both (the reminder alert hides the focus pill while it shows).</summary>
    private void SyncInfoContent()
    {
        bool focus = FocusOn && _alert is null;
        _focusShown = focus;
        InfoFocus.Visibility = focus ? Visibility.Visible : Visibility.Collapsed;
        InfoCount.Visibility = focus ? Visibility.Collapsed : Visibility.Visible;
    }

    private string FocusName()
    {
        if (_focus.Session is not { } s) return "TaskIsland: " + _vm.PillText;
        int left = s.MinutesLeft(DateTime.UtcNow);
        return $"TaskIsland focus: {left} minute{(left == 1 ? "" : "s")} left{(s.IsPaused ? ", paused" : "")}, {_focus.TaskTitle}";
    }

    /// <summary>Fills the focus pill for rest or hover and returns the island size in design units.</summary>
    private (double Width, double Height) ApplyFocusLayout(bool hover)
    {
        _focusHover = hover;
        var s = _focus.Session;
        if (s is not null)
        {
            var now = DateTime.UtcNow;
            FocusRing.Fraction = s.Fraction(now);
            int left = s.MinutesLeft(now);
            string time = FocusWords.Left(left, s.IsPaused);
            FocusText.Text = hover ? $"{time} · {_focus.TaskTitle}" : time;
            FocusText.MaxWidth = hover ? 150 : 170;
        }
        bool showFace = Mascot && !hover;
        if (showFace) EnsureFocusFace();
        FocusFaceHost.Visibility = showFace ? Visibility.Visible : Visibility.Collapsed;
        FocusButtons.Visibility = hover ? Visibility.Visible : Visibility.Collapsed;
        if (!hover)
        {
            InfoGrid.Width = 420;
            InfoGrid.Height = 36;
            return (Mascot ? 220 : 160, 36);
        }
        BuildFocusButtons();
        InfoGrid.Height = 56;
        InfoFocus.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        double w = Math.Clamp(Math.Ceiling(InfoFocus.DesiredSize.Width) + 44, 300, 520);
        InfoGrid.Width = Math.Max(420, w);
        return (w, 56);
    }

    private void EnsureFocusFace()
    {
        if (_focusFace is not null) return;
        const double scale = 0.3;
        _focusFace = new FaceRig { RenderTransform = new ScaleTransform(scale, scale) };
        FocusFaceHost.Children.Add(_focusFace);
        _focusFace.Show(Reaction.Focused, animate: false);
    }

    private void BuildFocusButtons()
    {
        FocusButtons.Children.Clear();
        bool paused = _focus.Session?.IsPaused == true;
        _focusPausedShown = paused;
        var actions = new List<PillAction>
        {
            paused
                ? new("Resume", "Resume focus", () => _focus.ResumeAsync(), Primary: true)
                : new("Pause", "Pause focus", () => _focus.PauseAsync(), Primary: true),
            new("+5 min", "Add 5 minutes", () => _focus.AddMinutesAsync(5)),
            new("Stop", "Stop focus", () => _focus.StopAsync()),
        };
        foreach (var a in actions)
        {
            var action = a;
            var button = new System.Windows.Controls.Button
            {
                Content = action.Text,
                Style = (Style)FindResource(action.Primary ? "PillButtonPrimary" : "PillButton"),
                Focusable = false,
            };
            AutomationProperties.SetName(button, action.Name);
            button.Click += (_, e) => { e.Handled = true; _ = RunFocusActionAsync(action); };
            FocusButtons.Children.Add(button);
        }
    }

    private async Task RunFocusActionAsync(PillAction action)
    {
        FileLogger.Info($"focus pill button: {action.Name}");
        try { await action.Run(); }
        catch (Exception ex) { FileLogger.Error($"focus pill button \"{action.Name}\" failed", ex); }
    }

    /// <summary>The session started, stopped, paused, resumed, got more time, or the displayed minute changed.</summary>
    private void OnFocusChanged()
    {
        _director.SetSuppressed(Suppression.Focus, FocusOn);
        _tuckTimer.Stop();
        if (_tucked && FocusOn) SlideTo(tucked: false);
        if (_expanded || _alert is not null) return;   // the panel is open or a reminder has the notch: Collapse / EndAlert redraw
        if (FocusOn != _focusShown)
        {
            // Started or ended: change the resting look (a face on screen finishes first; OnReactionEnded redraws).
            if (Host.State == IslandState.Reaction && _director.Current is not null) return;
            if (_hovering) GoInfo(); else GoResting(animate: true);
            return;
        }
        if (!FocusOn) return;
        // Same session: new minute, pause or resume, more time. Redraw in place at the size it already has.
        var s = _focus.Session;
        bool pauseChanged = s is not null && s.IsPaused != _focusPausedShown;
        var (w, h) = ApplyFocusLayout(_focusHover);
        if (pauseChanged || _focusHover) Host.AnimateTo(IslandState.Info, w, h, TimeSpan.Zero, FluentEase.Decelerate);
        AutomationProperties.SetName(Host, FocusName());
    }

    // ---- expand / collapse ----

    public void Expand()
    {
        if (_expanded) return;
        EndAlert(settle: false);
        _vm.PanelOpened();
        _expanded = true;
        _focusHover = false;
        _peekTimer.Stop();
        _tuckTimer.Stop();
        if (_tucked) SlideTo(tucked: false);
        StartAutoCollapse();
        _efficiency.Off();
        _director.End();
        _director.SetSuppressed(Suppression.PanelOpen, true);
        var sw = System.Diagnostics.Stopwatch.StartNew();
        EnsurePanel();
        DebugLog($"expand: EnsurePanel {sw.ElapsedMilliseconds} ms");

        _windowLarge = true;
        _openUp = _positioner.ShouldOpenUp(MaxPanelHeight);
        Reposition(); // grow first, while nothing moves (still wide after a reminder pill)
        WindowStyler.SetNoActivate(_hwnd, false);
        Activate();
        WindowStyler.BringToForeground(_hwnd);

        double panelLimit = _positioner.PanelHeightLimit(_openUp, MaxPanelHeight);
        double h = Host.MeasurePanel(panelLimit);
        FileLogger.Info(FormattableString.Invariant(
            $"panel opened {h:0.#} DIP (limit {panelLimit:0.#}, {(_openUp ? "up" : "down")})"));
        DebugLog($"expand: measured {sw.ElapsedMilliseconds} ms");
        Host.AnimateTo(IslandState.Panel, IslandPositioner.PanelWidthDip, h, _motion.MorphExpand, FluentEase.Decelerate,
            () => { RestoreWindowWidth(); Host.ShowShadow(true, _motion.Fast); });
        _panel!.FocusQuickAdd();
        AutomationProperties.SetName(Host, "TaskIsland: to-do panel");
    }

    public void Collapse()
    {
        if (!_expanded) return;
        _expanded = false;
        _autoCollapseTimer.Stop();
        _vm.CancelTransientUi(); // an open edit form or dialog card is dropped, not saved
        _vm.EndSearch();         // the search words are forgotten when the panel closes
        Host.ShowShadow(false, TimeSpan.Zero);
        EndPeekVisual();
        var d = _motion.MorphCollapse;
        void Done()
        {
            if (_expanded) return; // re-expanded during the collapse
            _windowLarge = false;
            _openUp = false;
            Reposition(); // shrink after, while nothing moves
            WindowStyler.SetNoActivate(_hwnd, true);
            _director.SetSuppressed(Suppression.PanelOpen, false);
            ApplyVisibility(); // hidden again if Hide, Pause or a full-screen app is still in effect
            Rested();
        }
        AnimateToRest(animate: true, d, faceAnimate: false, Done);
        AutomationProperties.SetName(Host, RestingName());
    }

    private void EnsurePanel()
    {
        if (_panel is not null) return;
        _panel = new PanelView(_vm, Mascot);
        _panel.SetListSwitcher(_settings.ListSwitcher);
        _panel.CollapseRequested += (_, _) => Collapse();
        _panel.ExitRequested += (_, _) => ((App)Application.Current).ExitApp();
        _panel.SettingsRequested += (_, _) =>
        {
            // The settings window is a normal window: collapse the island first so it does not sit over it.
            Collapse();
            ((App)Application.Current).OpenSettings();
        };
        _panel.SizeChanged += OnPanelSizeChanged;
        Host.Panel = _panel;
    }

    /// <summary>Rows added/removed or a filter switch: the clip re-animates to the new height (normal token).</summary>
    private void OnPanelSizeChanged(object sender, SizeChangedEventArgs e)
    {
        if (!_expanded || Host.State != IslandState.Panel || !e.HeightChanged) return;
        double h = Math.Min(e.NewSize.Height, _positioner.PanelHeightLimit(_openUp, MaxPanelHeight));
        if (Math.Abs(h - Host.IslandRect.Height) < 0.5) return;
        bool wasStill = !Host.IsAnimating;
        Host.ShowShadow(false, TimeSpan.Zero);
        Host.AnimateTo(IslandState.Panel, IslandPositioner.PanelWidthDip, h, wasStill ? _motion.Normal : _motion.MorphExpand,
            FluentEase.Decelerate, () => Host.ShowShadow(true, _motion.Fast));
    }

    protected override void OnPreviewKeyDown(KeyEventArgs e)
    {
        if (_expanded && HandlePanelKey(e)) return;
        base.OnPreviewKeyDown(e);
    }

    /// <summary>
    /// Esc closes the innermost thing first: the list menu, a dialog card, the open edit form, the search, the typed text, and only then the panel.
    /// Ctrl+1…9 jump to a list, Ctrl+0 shows All lists, Ctrl+D shows Today, Ctrl+Tab / Ctrl+Shift+Tab cycle (PLAN.md section 6.4).
    /// </summary>
    private bool HandlePanelKey(KeyEventArgs e)
    {
        var mods = Keyboard.Modifiers;
        // Esc with the list drop-down open closes only that menu.
        if (e.Key == Key.Escape && _panel?.CloseListMenu() == true)
        {
            e.Handled = true;
            return true;
        }
        if (e.Key == Key.Escape && _settings.CollapseOnEscape)
        {
            e.Handled = true;
            if (_vm.HasOverlay || _vm.Editing is not null) _vm.CancelTransientUi();
            else if (_vm.IsSearching) _vm.EndSearch();
            else if (_panel is { QuickAddHasText: true } p && p.IsKeyboardFocusWithin) p.ClearQuickAdd();
            else Collapse();
            return true;
        }
        if (mods != ModifierKeys.Control && !(mods == (ModifierKeys.Control | ModifierKeys.Shift) && e.Key == Key.Tab)) return false;
        if (_vm.HasOverlay) return false;
        if (e.Key == Key.F && mods == ModifierKeys.Control)
        {
            _vm.StartSearch();   // Ctrl+F
            e.Handled = true;
            return true;
        }
        int digit = e.Key is >= Key.D0 and <= Key.D9 ? e.Key - Key.D0 : e.Key is >= Key.NumPad0 and <= Key.NumPad9 ? e.Key - Key.NumPad0 : -1;
        if (digit >= 0)
        {
            _vm.SelectChipAt(digit);
            e.Handled = true;
            return true;
        }
        if (e.Key == Key.D && mods == ModifierKeys.Control)
        {
            _vm.SelectToday();   // Ctrl+D
            e.Handled = true;
            return true;
        }
        if (e.Key == Key.Tab)
        {
            _vm.SelectNextChip(mods.HasFlag(ModifierKeys.Shift) ? -1 : 1);
            e.Handled = true;
            return true;
        }
        return false;
    }

    protected override void OnClosing(CancelEventArgs e)
    {
        // ✕ and Alt+F4 only collapse; Exit is the only way out (PLAN.md section 7.5).
        if (!_allowClose)
        {
            e.Cancel = true;
            Collapse();
        }
        base.OnClosing(e);
    }

    // ---- view model reactions ----

    private void OnVmChanged(object? sender, PropertyChangedEventArgs e)
    {
        if (e.PropertyName != nameof(IslandViewModel.PillText)) return;
        // Count change: the number slides 6 px up while fading in, once.
        if (Host.State == IslandState.Info && !_motion.IsReduced)
        {
            Anim.Keys(CountSlide, TranslateTransform.YProperty, FluentEase.Decelerate, null, (0, 6), (_motion.Fast.TotalMilliseconds, 0));
            Anim.Keys(CountText, OpacityProperty, FluentEase.Decelerate, null, (0, 0), (_motion.Fast.TotalMilliseconds, 1));
        }
        if (!_expanded) AutomationProperties.SetName(Host, "TaskIsland: " + _vm.PillText);
    }

    /// <summary>Settings that change the island's look live (Phase 5 calls this from the Settings window).</summary>
    public void ApplyLookSettings()
    {
        FileLogger.Info($"look applied: mascot {Mascot}, notch width {_settings.NotchWidth}, opacity {_settings.PanelOpacity:0.##}, edge {_positioner.LastPlacement?.Pill.Edge}");
        Host.SetMascotLook(Mascot);
        Host.PanelOpacity = _settings.PanelOpacity;
        _panel?.SetMascot(Mascot);
        _panel?.SetListSwitcher(_settings.ListSwitcher);
        _director.SettingsChanged();
        if (!_expanded) GoResting(animate: false);
        if (_expanded) StartAutoCollapse();
    }

#if !DEBUG
    private static bool IsDemo => false;
#endif

    /// <summary>Debug builds only: state changes to %TEMP%\TaskIsland-debug.log (Release has no logging until Phase 4).</summary>
    [System.Diagnostics.Conditional("DEBUG")]
    private static void DebugLog(string message)
    {
        try
        {
            System.IO.File.AppendAllText(System.IO.Path.Combine(System.IO.Path.GetTempPath(), "TaskIsland-debug.log"),
                $"{DateTime.Now:HH:mm:ss.fff} {message}{Environment.NewLine}");
        }
        catch (System.IO.IOException) { }
    }

    private IntPtr WndProc(IntPtr hwnd, int msg, IntPtr wParam, IntPtr lParam, ref bool handled)
    {
#if DEBUG
        if (msg == Hotkeys.WM_HOTKEY && OnDebugHotkey(wParam.ToInt32())) handled = true;
#endif
        return IntPtr.Zero;
    }

#if DEBUG
    // ---- Debug-only helpers (compiled out of Release) ----

    private const int HotkeyCycleFaces = 0xB001, HotkeyTheme = 0xB002, HotkeyMascot = 0xB003;
    private int _debugFace = -1;
    private bool _demo;
    private bool IsDemo => _demo;

    private void RegisterDebugHotkeys()
    {
        const uint mods = Hotkeys.Control | Hotkeys.Alt | Hotkeys.Shift;
        Hotkeys.Register(_hwnd, HotkeyCycleFaces, mods, 0x46); // F: cycle the 12 faces
        Hotkeys.Register(_hwnd, HotkeyTheme, mods, 0x4C);      // L: light/dark
        Hotkeys.Register(_hwnd, HotkeyMascot, mods, 0x4D);     // M: mascot on/off
        Closed += (_, _) =>
        {
            Hotkeys.Unregister(_hwnd, HotkeyCycleFaces);
            Hotkeys.Unregister(_hwnd, HotkeyTheme);
            Hotkeys.Unregister(_hwnd, HotkeyMascot);
        };
    }

    private bool OnDebugHotkey(int id)
    {
        switch (id)
        {
            case HotkeyCycleFaces:
                _debugFace = (_debugFace + 1) % 12;
                _director.Force((Reaction)_debugFace);
                return true;
            case HotkeyTheme:
                ((App)Application.Current).ToggleTheme();
                return true;
            case HotkeyMascot:
                _settings.MascotEnabled = !_settings.MascotEnabled;
                ApplyLookSettings();
                return true;
        }
        return false;
    }

    /// <summary>
    /// Debug screenshots without screen capture: after <paramref name="delay"/> renders the window onto a plain blue
    /// backdrop, saves a PNG at the monitor's scale and exits. Nothing else on the screen can end up in the image.
    /// </summary>
    public void SnapAndExit(string path, TimeSpan delay)
    {
        var t = new DispatcherTimer { Interval = delay };
        t.Tick += (_, _) =>
        {
            t.Stop();
            FileLogger.Info($"snap: alert border {Host.HasAlertBorder}, opacity {Host.AlertBorderOpacity:0.00}");
            double scale = _positioner.Monitor?.Scale ?? 1;
            var root = (FrameworkElement)Content;
            int w = (int)Math.Round(root.ActualWidth * scale), h = (int)Math.Round(root.ActualHeight * scale);
            var island = new System.Windows.Media.Imaging.RenderTargetBitmap(w, h, 96 * scale, 96 * scale, PixelFormats.Pbgra32);
            island.Render(root);
            var visual = new DrawingVisual();
            using (var dc = visual.RenderOpen())
            {
                var bg = new LinearGradientBrush(Color.FromRgb(70, 110, 200), Color.FromRgb(30, 55, 140), 60);
                dc.DrawRectangle(bg, null, new Rect(0, 0, root.ActualWidth, root.ActualHeight));
                dc.DrawImage(island, new Rect(0, 0, root.ActualWidth, root.ActualHeight));
            }
            var final = new System.Windows.Media.Imaging.RenderTargetBitmap(w, h, 96 * scale, 96 * scale, PixelFormats.Pbgra32);
            final.Render(visual);
            var png = new System.Windows.Media.Imaging.PngBitmapEncoder();
            png.Frames.Add(System.Windows.Media.Imaging.BitmapFrame.Create(final));
            using (var f = System.IO.File.Create(path)) png.Save(f);
            ((App)Application.Current).ExitApp();
        };
        t.Start();
    }

    /// <summary>Debug screenshots: <c>--demo mini|info|peek|panel|face:Name</c> holds that state.</summary>
    public void RunDemo(string demo)
    {
        _demo = true;
        _director.HoldForever = true;
        if (demo.StartsWith("cycle:", StringComparison.OrdinalIgnoreCase) && int.TryParse(demo[6..], out int cycles))
        {
            // Expand/collapse N times (first after 4 s, then every 1.5 s): first-expand timing and leak checks.
            _demo = false;
            _director.HoldForever = false;
            int done = 0;
            var t = new DispatcherTimer { Interval = TimeSpan.FromSeconds(4) };
            t.Tick += (_, _) =>
            {
                t.Interval = TimeSpan.FromSeconds(0.75);
                if (_expanded) { Collapse(); if (++done >= cycles) t.Stop(); }
                else Expand();
            };
            t.Start();
            return;
        }
        if (demo.StartsWith("face:", StringComparison.OrdinalIgnoreCase)
            && Enum.TryParse<Reaction>(demo[5..], true, out var r))
        {
            _director.Force(r);
            return;
        }
        switch (demo.ToLowerInvariant())
        {
            case "info":
            case "peek":
                _hovering = true;
                _director.End();
                GoInfo();
                _peekTimer.Stop();
                if (demo.Equals("peek", StringComparison.OrdinalIgnoreCase))
                    Dispatcher.BeginInvoke(StartPeek, DispatcherPriority.Background);
                break;
            case "panel":
                _director.End();
                Expand();
                break;
            case "edit":       // Phase 3 screenshots: first row's edit form
            case "newlist":    // the list editor card
            case "deletelist": // the delete-list card
            case "calendar":   // the edit form with the due-date popup open
                _director.End();
                Expand();
                Dispatcher.BeginInvoke(() =>
                {
                    if (demo == "newlist") _vm.NewListCommand.Execute(null);
                    else if (demo == "deletelist") _vm.OpenDeleteListCommand.Execute(_vm.Chips.Skip(1).FirstOrDefault());
                    else if (_vm.Tasks.FirstOrDefault() is { } row)
                    {
                        row.EditCommand.Execute(null);
                        if (demo == "calendar") _panel?.OpenFirstCalendar();
                    }
                }, DispatcherPriority.ApplicationIdle);
                break;
            case "sleepy":
                _director.End();
                _face.ShowMini(sleepy: true, animate: false);
                break;
            default:
                _director.End();
                break;
        }
    }
#endif
}
