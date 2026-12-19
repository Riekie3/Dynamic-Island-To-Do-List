using CommunityToolkit.Mvvm.ComponentModel;

namespace TaskIsland.App.ViewModels;

/// <summary>One step in the open edit form (not saved until the owner presses Save). Id 0 = a new step.</summary>
public sealed partial class StepDraftViewModel(long id, string title, bool isDone) : ObservableObject
{
    public long Id { get; } = id;
    [ObservableProperty] private string _title = title;
    [ObservableProperty] private bool _isDone = isDone;
}
