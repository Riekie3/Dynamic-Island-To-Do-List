using System.Windows.Threading;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using TaskIsland.Core.Models;
using TaskIsland.Core.Services;

namespace TaskIsland.App.ViewModels;

/// <summary>
/// Search in the panel (docs/V1.2-BUILD.md D5): one box over the list switcher and the add box, results from every list.
/// The words are never logged or saved; they live in memory until the search ends.
/// </summary>
public sealed partial class IslandViewModel
{
    private static readonly TimeSpan SearchDelay = TimeSpan.FromMilliseconds(120);

    private DispatcherTimer? _searchTimer;
    private string _activeQuery = "";
    private int _searchFound;

    [ObservableProperty] private bool _isSearching;
    [ObservableProperty] private string _searchText = "";

    /// <summary>The words the rows highlight (empty when not searching or nothing typed yet).</summary>
    public string SearchQuery => IsSearching ? _activeQuery : "";

    /// <summary>The panel moves the keyboard to the search box.</summary>
    public event EventHandler? SearchFocusRequested;

    partial void OnIsSearchingChanged(bool value) => OnPropertyChanged(nameof(CanReorder));

    partial void OnSearchTextChanged(string value)
    {
        if (!IsSearching) return;
        _searchTimer ??= OneShot(SearchDelay, () => _ = ApplySearchAsync());
        _searchTimer.Stop();
        _searchTimer.Start();   // one-shot: the search runs 120 ms after the last key
    }

    /// <summary>The magnifier button and Ctrl+F. Already searching: just put the keyboard back in the box.</summary>
    [RelayCommand]
    public void StartSearch()
    {
        if (!IsSearching)
        {
            CancelTransientUi();
            CancelAllLingering();
            _activeQuery = "";
            _searchFound = 0;
            SearchText = "";
            IsSearching = true;
            _ = RunAsync("start the search", () => { RefreshCounts(); return ReconcileAsync(); });
        }
        SearchFocusRequested?.Invoke(this, EventArgs.Empty);
    }

    /// <summary>The cross in the box, Esc, or the panel collapsing.</summary>
    [RelayCommand]
    public void EndSearch()
    {
        if (!IsSearching) return;
        EndSearchCore();
        _ = RunAsync("leave the search", () => { RefreshCounts(); return ReconcileAsync(); });
    }

    /// <summary>Forgets the words without reloading the rows (the caller reconciles).</summary>
    private void EndSearchCore()
    {
        _searchTimer?.Stop();
        IsSearching = false;
        _activeQuery = "";
        SearchText = "";
        _searchFound = 0;
    }

    private Task ApplySearchAsync()
    {
        if (!IsSearching) return Task.CompletedTask;
        _activeQuery = SearchText.Trim();
        return RunAsync("search", () => { RefreshCounts(); return ReconcileAsync(); });
    }

    private string FoundText() => _activeQuery.Length == 0 ? "" : $"{_searchFound} found";
}
