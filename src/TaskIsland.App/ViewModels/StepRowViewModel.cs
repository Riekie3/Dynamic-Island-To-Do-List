using CommunityToolkit.Mvvm.ComponentModel;

namespace TaskIsland.App.ViewModels;

/// <summary>One step shown under a task row. Ticking it saves at once (the task's own edit form is not involved).</summary>
public sealed partial class StepRowViewModel(long id, string title, bool isDone, Action<StepRowViewModel> toggled) : ObservableObject
{
    private bool _silent;

    public long Id { get; } = id;
    [ObservableProperty] private string _title = title;
    [ObservableProperty] private bool _isDone = isDone;

    partial void OnIsDoneChanged(bool value)
    {
        if (!_silent) toggled(this);
    }

    /// <summary>Sets the tick without saving (the row is being refreshed from the database, or a failed save is undone).</summary>
    public void SetDoneSilently(bool value)
    {
        _silent = true;
        IsDone = value;
        _silent = false;
    }
}
